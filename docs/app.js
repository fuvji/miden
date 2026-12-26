;(() => {
  const REPO = "fuvji/Miden";
  const RAW = `https://raw.githubusercontent.com/${REPO}/main`;
  const RELEASES = `https://github.com/${REPO}/releases/latest/download`;

  const names = { windows: "Windows", macos: "macOS", linux: "Linux" };

  const detect = () => {
    const ua = navigator.userAgent || "";
    const platform = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || "";
    const target = `${platform} ${ua}`.toLowerCase();
    if (/win/.test(target)) return "windows";
    if (/mac|iphone|ipad/.test(target)) return "macos";
    if (/linux|x11|ubuntu|fedora|arch|cros/.test(target)) return "linux";
    return "windows";
  };

  const detectArch = () => {
    const value = (navigator.userAgentData && navigator.userAgentData.architecture) || "";
    if (/arm/i.test(value) || /aarch64|arm64/i.test(navigator.userAgent)) return "arm64";
    return "x64";
  };

  const platforms = (arch) => ({
    windows: {
      title: "Windows",
      meta: "Windows 10/11 · x64 · app",
      download: "Download for Windows",
      asset: "miden-windows-x64.zip",
      command: `irm ${RAW}/installer/install.ps1 | iex`,
      note: "Installs Miden to Program Files, adds the desktop shortcut and Apps & Features entry, then strips and locks every Roblox install on the PC.",
    },
    macos: {
      title: "macOS",
      meta: "macOS 12+ · Apple silicon · Intel",
      download: "Download for macOS",
      asset: arch === "arm64" ? "miden-macos-arm64.tar.gz" : "miden-macos-x64.tar.gz",
      command: `curl -fsSL ${RAW}/installer/install.sh | sh`,
      note: "Installs the miden CLI to ~/.local/bin. It finds Roblox.app, keeps only Metal shaders and locks every folder it touches.",
    },
    linux: {
      title: "Linux",
      meta: "Linux x64 · Vulkan · Vinegar · Grapejuice",
      download: "Download for Linux",
      asset: "miden-linux-x64.tar.gz",
      command: `curl -fsSL ${RAW}/installer/install.sh | sh`,
      note: "A static musl binary. Detects Vinegar (native and Flatpak) and Grapejuice prefixes, keeps only Vulkan shaders and launches through your runner.",
    },
  });

  const root = document.documentElement;
  const tabs = Array.from(document.querySelectorAll(".os-tabs button[data-os]"));
  const title = document.querySelector("[data-os-title]");
  const meta = document.querySelector("[data-os-meta]");
  const download = document.querySelector("[data-download]");
  const downloadLabel = document.querySelector("[data-download-label]");
  const command = document.querySelector("[data-command]");
  const note = document.querySelector("[data-os-note]");
  const badge = document.querySelector("[data-detected-badge]");
  const detectCopy = document.querySelector("[data-detect]");
  const copy = document.querySelector("[data-copy]");
  const indicator = document.querySelector(".tab-indicator");

  const detectedOs = detect();
  const detectedArch = detectArch();
  let current = detectedOs;

  const paint = (id, detected) => {
    current = id;
    const info = platforms(detectedArch)[id];
    root.dataset.os = id;
    for (const tab of tabs) tab.setAttribute("aria-selected", String(tab.dataset.os === id));
    if (title) title.textContent = info.title;
    if (meta) meta.textContent = info.meta;
    if (downloadLabel) downloadLabel.textContent = info.download;
    if (command) command.textContent = info.command;
    if (note) note.textContent = info.note;
    if (download) {
      download.setAttribute("href", `${RELEASES}/${info.asset}`);
      download.setAttribute("aria-label", info.download);
    }
    if (badge) badge.hidden = !detected;
    const active = tabs.find((tab) => tab.dataset.os === id);
    if (active && indicator) {
      indicator.style.width = `${active.offsetWidth}px`;
      indicator.style.transform = `translateX(${active.offsetLeft - 8}px)`;
    }
  };

  paint(detectedOs, true);
  if (detectCopy) {
    detectCopy.textContent = `Detected ${names[detectedOs]} · ${detectedArch}`;
  }

  for (const tab of tabs) {
    tab.addEventListener("click", () => paint(tab.dataset.os, tab.dataset.os === detectedOs));
  }

  window.addEventListener("resize", () => paint(current, current === detectedOs));

  if (copy && command) {
    copy.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(command.textContent.trim());
        copy.textContent = "Copied";
        setTimeout(() => (copy.textContent = "Copy"), 1600);
      } catch {
        copy.textContent = "Select";
      }
    });
  }

  if ("IntersectionObserver" in window) {
    const reveal = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            entry.target.classList.add("in");
            reveal.unobserve(entry.target);
          }
        }
      },
      { rootMargin: "0px 0px -8% 0px" },
    );
    for (const element of document.querySelectorAll(".shot, .chips li, .card, .steps li, .included li, .faq-list details")) {
      element.classList.add("reveal");
      reveal.observe(element);
    }
  }
})();
