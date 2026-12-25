//! Programs and servers that send the emails.

use std::{net::ToSocketAddrs, path::PathBuf, sync::mpsc, thread, time::Duration};

use lettre::{
    Message, SendmailTransport, SmtpTransport, Transport as _,
    transport::smtp::{
        authentication::Credentials,
        client::{Tls, TlsParameters},
    },
};

use amc_project::Project;
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

const TIMEOUT: Duration = Duration::from_secs(30);
/// Without the network, some systems look for a name for a long time.
const NAME_TIMEOUT: Duration = Duration::from_secs(10);

/// What sends the emails.
#[derive(Debug, Clone)]
pub enum Server {
    /// A program on this computer. There is a usual place.
    Sendmail(Option<PathBuf>),
    Smtp(Smtp),
}

impl Server {
    /// Server in the preferences of the user, with the password that AMC keeps
    /// in another file. The options of the project are not used: they could
    /// send the password to another server, or start another program.
    pub fn from_project(project: &Project, password: Option<String>) -> Result<Self> {
        let options = project.options();
        let text = |name| options.preferred(name).filter(|value| !value.is_empty());
        if text("email_transport") != Some("SMTP") {
            let program = text("email_sendmail_path").map(PathBuf::from);
            // Another computer can have it elsewhere.
            return Ok(Self::Sendmail(program.filter(|program| program.is_file())));
        }
        let port = text("email_smtp_port").map(|port| {
            port.trim().parse().map_err(|_| Error::InvalidOption {
                name: "email_smtp_port",
                value: port.to_owned(),
            })
        });
        let user = text("email_smtp_user").map(|user| {
            let password = password.ok_or(Error::NoPassword)?;
            Ok::<_, Error>((user.to_owned(), password))
        });
        Ok(Self::Smtp(Smtp {
            host: text("email_smtp_host").unwrap_or("smtp").to_owned(),
            port: port.transpose()?,
            security: match text("email_smtp_ssl") {
                None | Some("0") => Security::None,
                Some("1" | "ssl") => Security::Tls,
                Some("starttls") => Security::StartTls,
                Some(value) => {
                    return Err(Error::InvalidOption {
                        name: "email_smtp_ssl",
                        value: value.to_owned(),
                    });
                }
            },
            user: user.transpose()?,
        }))
    }
}

#[derive(Clone)]
pub struct Smtp {
    pub host: String,
    /// The usual one for the security by default.
    pub port: Option<u16>,
    pub security: Security,
    /// Name and password.
    pub user: Option<(String, String)>,
}

/// What can be shown of a [`Server`]: not the password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "transport", rename_all = "lowercase")]
pub enum ServerSummary {
    Sendmail {
        /// The usual one if it is absent.
        program: Option<PathBuf>,
    },
    Smtp {
        host: String,
        port: u16,
        security: Security,
        user: Option<String>,
        /// The server would be refused: the password would not be encrypted.
        visible_password: bool,
    },
}

impl Server {
    pub fn summary(&self) -> ServerSummary {
        match self {
            Self::Sendmail(program) => ServerSummary::Sendmail {
                program: program.clone(),
            },
            Self::Smtp(smtp) => ServerSummary::Smtp {
                host: smtp.host.clone(),
                port: smtp.port(),
                security: smtp.security,
                user: smtp.user.as_ref().map(|(name, _)| name.clone()),
                visible_password: smtp.shows_password(),
            },
        }
    }
}

/// The password is not shown.
impl std::fmt::Debug for Smtp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Smtp")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("security", &self.security)
            .field("user", &self.user.as_ref().map(|(name, _)| name))
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Security {
    None,
    Tls,
    /// The connection is encrypted after its start.
    StartTls,
}

pub enum Transport {
    Sendmail(SendmailTransport),
    Smtp(SmtpTransport),
}

impl Transport {
    /// Checks the server and the password too.
    pub fn connect(server: &Server) -> Result<Self> {
        let transport = match server {
            Server::Sendmail(program) => {
                let usual = ["/usr/sbin", "/usr/bin", "/sbin", "/bin"];
                let usual = usual.map(|folder| PathBuf::from(folder).join("sendmail"));
                let program = match program {
                    Some(program) => Some(program.clone()),
                    None => usual.into_iter().find(|program| program.is_file()),
                };
                let program = program.filter(|program| program.is_file());
                Self::Sendmail(SendmailTransport::new_with_command(
                    program.ok_or(Error::NoSendmail)?,
                ))
            }
            Server::Smtp(smtp) => Self::Smtp(smtp.transport()?),
        };
        transport.check().map_err(Error::Mail)?;
        Ok(transport)
    }

    pub fn send(&self, message: &Message) -> Result<(), String> {
        match self {
            Self::Sendmail(sendmail) => sendmail.send(message).map_err(reason),
            Self::Smtp(smtp) => smtp.send(message).map(drop).map_err(reason),
        }
    }

    /// Whether other emails can be sent.
    pub fn check(&self) -> Result<(), String> {
        match self {
            Self::Sendmail(_) => Ok(()),
            Self::Smtp(smtp) => match smtp.test_connection() {
                Ok(true) => Ok(()),
                Ok(false) => Err("the server closed the connection".into()),
                Err(error) => Err(reason(error)),
            },
        }
    }
}

impl Smtp {
    fn shows_password(&self) -> bool {
        let local = matches!(self.host.as_str(), "localhost" | "127.0.0.1" | "::1");
        self.security == Security::None && self.user.is_some() && !local
    }

    fn port(&self) -> u16 {
        self.port.unwrap_or(match self.security {
            Security::None => 25,
            Security::Tls => 465,
            Security::StartTls => 587,
        })
    }

    /// Looks for the address of the server, to tell this error from the others.
    fn find(&self) -> Result<()> {
        let (sender, receiver) = mpsc::channel();
        let (host, port) = (self.host.clone(), self.port());
        // The system cannot be interrupted: the thread ends when it answers.
        thread::spawn(move || {
            let found = (host, port).to_socket_addrs();
            let _ = sender.send(found.is_ok_and(|mut found| found.next().is_some()));
        });
        match receiver.recv_timeout(NAME_TIMEOUT) {
            Ok(true) => Ok(()),
            _ => Err(Error::UnknownHost(self.host.clone())),
        }
    }

    fn transport(&self) -> Result<SmtpTransport> {
        if self.shows_password() {
            return Err(Error::VisiblePassword);
        }
        self.find()?;
        let tls = || {
            let tls = TlsParameters::new(self.host.clone());
            tls.map_err(|error| Error::Mail(reason(error)))
        };
        let tls = match self.security {
            Security::None => Tls::None,
            Security::Tls => Tls::Wrapper(tls()?),
            Security::StartTls => Tls::Required(tls()?),
        };
        let mut builder = SmtpTransport::builder_dangerous(&self.host)
            .port(self.port())
            .timeout(Some(TIMEOUT))
            .tls(tls);
        if let Some((name, password)) = &self.user {
            let credentials = Credentials::new(name.clone(), password.clone());
            builder = builder.credentials(credentials);
        }
        Ok(builder.build())
    }
}

/// An error with its causes, on one line.
fn reason(error: impl std::error::Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        let error_text = error.to_string();
        if !text.contains(&error_text) {
            text = format!("{text}: {error_text}");
        }
        cause = error.source();
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
