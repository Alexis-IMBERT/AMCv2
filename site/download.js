// Puts forward the download for the system of the browser. Without this script,
// or on a phone or an unknown system, all the downloads stay at the same level.
{
  const agent = navigator.userAgent;
  // An iPad says that it is a Mac, but no Mac has a touch screen.
  const system = /Windows NT/.test(agent)
    ? "windows"
    : /Macintosh/.test(agent) && navigator.maxTouchPoints < 2
      ? "macos"
      : /Linux (x86_64|i686)/.test(agent) && !/Android/.test(agent)
        ? "linux"
        : null;
  const card = document.querySelector(`.downloads [data-system="${system}"]`);
  if (card) {
    card.classList.add("yours");
    card.parentElement.prepend(card);
    card.after(document.getElementById("others"));
    document.getElementById("others").hidden = false;

    const button = document.getElementById("download");
    button.textContent = card.dataset.label;
    // Linux has several kinds of files: the choice is made in the section.
    const files = card.querySelectorAll("[data-file]");
    if (files.length === 1) button.href = files[0].href;
  }
}
