//! Emails with the annotated sheets.

use std::{
    ops::ControlFlow,
    panic::resume_unwind,
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard, PoisonError,
        mpsc::{self, RecvTimeoutError},
    },
    thread::{self, sleep},
    time::{Duration, Instant},
};

use amc_project::{Preferences, Project};
use amc_report::{
    Error, Mail, MailKind, Mailing, Mails, Security, Server, ServerSummary, Smtp, mails, send,
    send_test,
};
use serde::{Deserialize, Serialize};
use tauri::{State, ipc::Channel};

use crate::{
    commands::{Failure, Result, open, text},
    results::settings,
    stopping::Stopping,
};

/// Who sends the emails, and how. The window keeps it, without the password.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Account {
    /// Whether the program sendmail of this computer sends them.
    sendmail: bool,
    host: String,
    port: Option<u16>,
    security: Security,
    /// Empty if the server does not ask for a password.
    user: String,
    sender: String,
    cc: String,
    bcc: String,
    /// Seconds between two emails.
    delay: f64,
}

#[derive(Serialize, Deserialize)]
pub struct Text {
    /// Column with the addresses: the one that has the most of them if absent.
    column: Option<String>,
    subject: String,
    text: String,
    html: bool,
}

#[derive(Serialize)]
pub struct Defaults {
    /// That of AMC, if it has one.
    account: Option<Account>,
    message: Text,
    columns: Vec<String>,
}

/// Time between two looks at what the user asked.
const STEP: Duration = Duration::from_millis(100);

/// Emails that the user has seen: nothing else is sent.
struct Prepared {
    project: PathBuf,
    mailing: Mailing,
    account: Account,
    mails: Mails,
}

#[derive(Default)]
pub struct Outbox(Mutex<Option<Prepared>>);

impl Outbox {
    fn lock(&self) -> MutexGuard<'_, Option<Prepared>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Server of the preferences of AMC, with its password if there is one.
fn amc_server(project: &Project) -> Result<Option<(Server, Option<String>)>> {
    let Some(preferences) = Preferences::of_user(None).map_err(text)? else {
        return Ok(None);
    };
    // The password is not needed to know the server.
    let server = Server::from_project(project, Some(String::new())).map_err(text)?;
    Ok(Some((server, preferences.smtp_password())))
}

fn is_same(account: &Account, server: &ServerSummary) -> bool {
    match server {
        ServerSummary::Sendmail { .. } => account.sendmail,
        ServerSummary::Smtp {
            host,
            port,
            security,
            user,
            ..
        } => {
            let account = smtp(account, String::new()).summary();
            matches!(account, ServerSummary::Smtp { host: h, port: p, security: s, user: u, .. }
                if h == *host && p == *port && s == *security && u == *user)
        }
    }
}

fn smtp(account: &Account, password: String) -> Server {
    let user = account.user.trim();
    Server::Smtp(Smtp {
        host: account.host.trim().to_owned(),
        port: account.port,
        security: account.security,
        user: (!user.is_empty()).then(|| (user.to_owned(), password)),
    })
}

/// The password of AMC is only for its own server.
fn server(
    account: &Account,
    password: Option<String>,
    amc: Option<(Server, Option<String>)>,
) -> std::result::Result<Server, Failure> {
    let amc = amc.filter(|(server, _)| is_same(account, &server.summary()));
    if account.sendmail {
        return Ok(amc.map_or(Server::Sendmail(None), |(server, _)| server));
    }
    let password = password.or_else(|| amc?.1);
    if password.is_none() && !account.user.trim().is_empty() {
        return Err(Failure::new("password", Error::NoPassword));
    }
    Ok(smtp(account, password.unwrap_or_default()))
}

fn account(mailing: &Mailing, server: &Server) -> Account {
    let mut account = Account {
        sendmail: true,
        host: String::new(),
        port: None,
        security: Security::StartTls,
        user: String::new(),
        sender: mailing.sender.clone(),
        cc: mailing.cc.clone(),
        bcc: mailing.bcc.clone(),
        delay: mailing.delay.as_secs_f64(),
    };
    if let Server::Smtp(smtp) = server {
        account.sendmail = false;
        account.host.clone_from(&smtp.host);
        account.port = smtp.port;
        account.security = smtp.security;
        account.user = smtp.user.as_ref().map_or_else(String::new, |u| u.0.clone());
    }
    account
}

#[tauri::command(async)]
pub fn mail_defaults(project: PathBuf, language: &str) -> Result<Defaults> {
    let project = open(&project)?;
    let settings = settings(&project, language)?;
    let mailing = Mailing::from_project(&project, MailKind::Annotated, settings.language);
    let list = settings.students.list.is_some();
    let list = list.then(|| amc_association::Students::read(&settings.students));
    let columns = list.transpose().map_err(text)?.map(|list| list.columns);
    let columns: Vec<_> = columns.into_iter().flatten().map(|c| c.name).collect();
    Ok(Defaults {
        account: amc_server(&project)?.map(|(server, _)| account(&mailing, &server)),
        message: Text {
            column: mailing.column.filter(|column| columns.contains(column)),
            subject: mailing.subject,
            text: mailing.text,
            html: mailing.html,
        },
        columns,
    })
}

/// Nothing is sent. `again` adds the sheets that were sent before.
#[tauri::command(async)]
pub fn prepare_mails(
    project: PathBuf,
    language: &str,
    account: Account,
    message: Text,
    again: bool,
    outbox: State<Outbox>,
) -> Result<Mails> {
    *outbox.lock() = None;
    let opened = open(&project)?;
    let settings = settings(&opened, language)?;
    let mailing = Mailing {
        sender: account.sender.clone(),
        cc: account.cc.clone(),
        bcc: account.bcc.clone(),
        column: message.column,
        subject: message.subject,
        text: message.text,
        html: message.html,
        again,
        ..Mailing::from_project(&opened, MailKind::Annotated, settings.language)
    };
    let mails = mails(&opened, &settings, &mailing, None).map_err(text)?;
    *outbox.lock() = Some(Prepared {
        project,
        mailing,
        account,
        mails: mails.clone(),
    });
    Ok(mails)
}

/// Takes what was prepared for a project, so that it is not sent twice.
fn take(outbox: &Outbox, project: &Path) -> Result<Prepared> {
    let prepared = outbox
        .lock()
        .take_if(|prepared| prepared.project == project);
    prepared.ok_or_else(|| "prepare the emails again".into())
}

/// Whether AMC has a password for this server.
#[tauri::command(async)]
pub fn has_amc_password(project: PathBuf, account: Account) -> Result<bool> {
    let amc = amc_server(&open(&project)?)?;
    Ok(amc.is_some_and(|(server, password)| {
        password.is_some() && is_same(&account, &server.summary())
    }))
}

fn failure(error: Error) -> Failure {
    let code = match &error {
        Error::UnknownHost(_) => "host",
        _ => return text(error).into(),
    };
    Failure::new(code, text(error))
}

/// Puts it back, unless other emails were prepared since.
fn put_back(outbox: &Outbox, prepared: Prepared) {
    outbox.lock().get_or_insert(prepared);
}

/// Sends the emails that were prepared, with `delay` seconds between two of
/// them. `progress` receives each of them.
#[tauri::command(async)]
pub fn send_mails(
    project: PathBuf,
    work: &str,
    password: Option<String>,
    delay: f64,
    progress: Channel<Mail>,
    outbox: State<Outbox>,
    stopping: State<Stopping>,
) -> std::result::Result<Mails, Failure> {
    let delay = Duration::try_from_secs_f64(delay).map_err(text)?;
    let prepared = take(&outbox, &project)?;
    let is_stopped = || stopping.is_asked(work);
    let mut started = false;
    let result = (|| {
        let project = open(&project)?;
        let server = server(&prepared.account, password, amc_server(&project)?)?;
        let mails = prepared.mails.clone();
        let mut left = mails.mails.len();
        // The user can stop during the time between two emails.
        let mailing = Mailing {
            delay: Duration::ZERO,
            ..prepared.mailing.clone()
        };
        send(&project, &mailing, &server, mails, |mail| {
            started = true;
            // The emails are sent even if the window cannot show them.
            let _ = progress.send(mail.clone());
            left -= 1;
            match left {
                0 => ControlFlow::Continue(()),
                _ => wait(delay, is_stopped),
            }
        })
        .map_err(|error| {
            // An email may have been accepted before the project was changed.
            started |= matches!(error, Error::Sql(_));
            failure(error)
        })
    })();
    // The user can try again with another password.
    if result.is_err() && !started {
        put_back(&outbox, prepared);
    }
    result
}

/// Result of `action`, or nothing if the user stops before its end.
fn unless_stopped<T: Send + 'static>(
    action: impl FnOnce() -> T + Send + 'static,
    is_stopped: impl Fn() -> bool,
) -> Option<T> {
    let (sender, receiver) = mpsc::channel();
    let thread = thread::spawn(move || {
        let _ = sender.send(action());
    });
    loop {
        match receiver.recv_timeout(STEP) {
            Ok(result) => return Some(result),
            Err(RecvTimeoutError::Timeout) if is_stopped() => return None,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                // The thread can only end without a result after a panic.
                match thread.join() {
                    Err(panic) => resume_unwind(panic),
                    Ok(()) => return None,
                }
            }
        }
    }
}

/// Waits before the next email, unless the user stops.
fn wait(delay: Duration, is_stopped: impl Fn() -> bool) -> ControlFlow<()> {
    let start = Instant::now();
    loop {
        if is_stopped() {
            return ControlFlow::Break(());
        }
        let left = delay.saturating_sub(start.elapsed());
        if left.is_zero() {
            return ControlFlow::Continue(());
        }
        sleep(left.min(STEP));
    }
}

/// Sends the email of a sheet to the sender only. If the user stops, this does
/// not wait for the server anymore.
#[tauri::command(async)]
pub fn send_test_mail(
    project: PathBuf,
    work: &str,
    password: Option<String>,
    index: usize,
    outbox: State<Outbox>,
    stopping: State<Stopping>,
) -> std::result::Result<(), Failure> {
    let prepared = take(&outbox, &project)?;
    let result = (|| {
        let server = server(&prepared.account, password, amc_server(&open(&project)?)?)?;
        let mail = prepared
            .mails
            .mails
            .get(index)
            .cloned()
            .ok_or_else(|| "no such email".to_owned())?;
        let (mailing, mails) = (prepared.mailing.clone(), prepared.mails.clone());
        let send = move || send_test(&mailing, &server, &mails, &mail);
        match unless_stopped(send, || stopping.is_asked(work)) {
            Some(result) => result.map_err(failure),
            None => Err(Failure::new("stopped", "the test was stopped")),
        }
    })();
    put_back(&outbox, prepared);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amc(password: &str) -> Option<(Server, Option<String>)> {
        let server = Server::Smtp(Smtp {
            host: "smtp.example.org".into(),
            port: None,
            security: Security::StartTls,
            user: Some(("me".into(), String::new())),
        });
        Some((server, Some(password.into())))
    }

    fn password(server: &Server) -> &str {
        let Server::Smtp(smtp) = server else {
            panic!("not an SMTP server")
        };
        &smtp.user.as_ref().unwrap().1
    }

    #[test]
    fn does_not_wait_for_what_the_user_stopped() {
        assert_eq!(unless_stopped(|| 1, || false), Some(1));
        let (end, wait) = mpsc::channel::<()>();
        let blocked = move || wait.recv().is_ok();
        assert_eq!(unless_stopped(blocked, || true), None);
        drop(end);
    }

    #[test]
    fn gives_the_password_of_amc_to_its_server_only() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("options.xml"), "<project/>").unwrap();
        let project = Project::open(folder.path()).unwrap();
        let mailing =
            Mailing::from_project(&project, MailKind::Annotated, amc_report::Language::English);
        let mut other = account(&mailing, &amc("secret").unwrap().0);
        let found = server(&other, None, amc("secret")).unwrap();
        assert_eq!(password(&found), "secret");
        let found = server(&other, Some("mine".into()), amc("secret")).unwrap();
        assert_eq!(password(&found), "mine");
        assert!(server(&other, None, None).is_err());

        other.port = Some(587);
        assert!(server(&other, None, amc("secret")).is_ok());
        other.host = "smtp.example.com".into();
        assert!(server(&other, None, amc("secret")).is_err());
        other.user = String::new();
        let found = server(&other, None, amc("secret")).unwrap();
        assert!(matches!(found, Server::Smtp(Smtp { user: None, .. })));
        other.sendmail = true;
        let found = server(&other, None, amc("secret")).unwrap();
        assert!(matches!(found, Server::Sendmail(None)));
    }
}
