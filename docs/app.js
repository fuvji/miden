;(() => {
  const REPO = "fuvji/Miden";
  const RAW = `https://raw.githubusercontent.com/${REPO}/main`;
  const RELEASES = `https://github.com/${REPO}/releases/latest/download`;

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
      meta: "Windows 10/11 · x64 · Setup",
      download: "Download Setup",
      asset: "miden-windows-x64.zip",
      command: `irm ${RAW}/installer/install.ps1 | iex`,
      note: "Setup adds Miden and Uninstall Miden to Start Menu and Desktop, makes Miden your Roblox link handler, and installs Roblox only if it is missing.",
    },
    macos: {
      title: "macOS",
      meta: "macOS 12+ · Apple silicon · Intel",
      download: "Download for macOS",
      asset: arch === "arm64" ? "miden-macos-arm64.tar.gz" : "miden-macos-x64.tar.gz",
      command: `curl -fsSL ${RAW}/installer/install.sh | sh`,
      note: "Installs the miden CLI to ~/.local/bin. Same core: wipes junk, keeps one shader set, locks every folder.",
    },
    linux: {
      title: "Linux",
      meta: "Linux x64 · Vulkan · Vinegar · Grapejuice",
      download: "Download for Linux",
      asset: "miden-linux-x64.tar.gz",
      command: `curl -fsSL ${RAW}/installer/install.sh | sh`,
      note: "A static binary. Finds Vinegar and Grapejuice, wipes junk, keeps Vulkan only and launches through your runner.",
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
  const copy = document.querySelector("[data-copy]");
  const indicator = document.querySelector(".tab-indicator");

  const detectedOs = detect();
  const detectedArch = detectArch();
  let current = detectedOs;

  const paint = (id) => {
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
    const active = tabs.find((tab) => tab.dataset.os === id);
    if (active && indicator) {
      indicator.style.width = `${active.offsetWidth}px`;
      indicator.style.transform = `translateX(${active.offsetLeft - 8}px)`;
    }
  };

  paint(detectedOs);

  for (const tab of tabs) {
    tab.addEventListener("click", () => paint(tab.dataset.os));
  }

  window.addEventListener("resize", () => paint(current));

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

  // ---------- Preview carousel ----------

  const carousel = document.querySelector("[data-carousel]");
  if (carousel) {
    const track = carousel.querySelector("[data-track]");
    const slides = Array.from(carousel.querySelectorAll(".slide"));
    const dots = carousel.querySelector("[data-dots]");
    const prev = carousel.querySelector("[data-prev]");
    const next = carousel.querySelector("[data-next]");
    const reduced = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    let index = 0;
    let timer = 0;

    const buttons = slides.map((_, i) => {
      const b = document.createElement("button");
      b.type = "button";
      b.setAttribute("aria-label", `Preview ${i + 1} of ${slides.length}`);
      b.addEventListener("click", () => {
        show(i);
        restart();
      });
      if (dots) dots.appendChild(b);
      return b;
    });

    const show = (i) => {
      index = (i + slides.length) % slides.length;
      if (track) track.style.transform = `translateX(-${index * 100}%)`;
      buttons.forEach((b, n) => b.setAttribute("aria-current", String(n === index)));
      slides.forEach((s, n) => s.setAttribute("aria-hidden", String(n !== index)));
    };

    const step = (delta) => {
      show(index + delta);
      restart();
    };

    const restart = () => {
      window.clearInterval(timer);
      if (!reduced) timer = window.setInterval(() => show(index + 1), 5200);
    };

    if (prev) prev.addEventListener("click", () => step(-1));
    if (next) next.addEventListener("click", () => step(1));
    carousel.addEventListener("mouseenter", () => window.clearInterval(timer));
    carousel.addEventListener("mouseleave", restart);
    carousel.addEventListener("focusin", () => window.clearInterval(timer));
    carousel.addEventListener("focusout", restart);
    carousel.addEventListener("keydown", (event) => {
      if (event.key === "ArrowLeft") step(-1);
      if (event.key === "ArrowRight") step(1);
    });
    show(0);
    restart();
  }

  // ---------- Reveal on scroll ----------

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
    for (const element of document.querySelectorAll(".card, .steps li, .faq-list details, .stat, .dev")) {
      element.classList.add("reveal");
      reveal.observe(element);
    }
  }
})();
