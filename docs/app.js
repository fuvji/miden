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
      asset: "Miden-Setup.exe",
      command: `irm ${RAW}/installer/install.ps1 | iex`,
      note: "Adds Desktop and Start Menu shortcuts. Installs Roblox only if missing.",
    },
    macos: {
      title: "macOS",
      meta: "macOS 12+ · Apple silicon · Intel",
      download: "Download for macOS",
      asset: arch === "arm64" ? "miden-macos-arm64.tar.gz" : "miden-macos-x64.tar.gz",
      command: `curl -fsSL ${RAW}/installer/install.sh | sh`,
      note: "Installs the miden CLI to ~/.local/bin. Junk gone. Locks every folder.",
    },
    linux: {
      title: "Linux",
      meta: "Linux x64 · Vulkan · Vinegar · Grapejuice",
      download: "Download for Linux",
      asset: "miden-linux-x64.tar.gz",
      command: `curl -fsSL ${RAW}/installer/install.sh | sh`,
      note: "One static binary. Finds Vinegar and Grapejuice. Junk gone. Vulkan only.",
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
    const count = carousel.querySelector("[data-count]");
    const video = carousel.querySelector("[data-preview-video]");
    const videoSlide = video ? video.closest(".slide") : null;
    const pad = (n) => String(n).padStart(2, "0");
    let index = 0;
    let timer = 0;

    const buttons = slides.map((_, i) => {
      const b = document.createElement("button");
      b.type = "button";
      b.setAttribute("aria-label", `Preview ${i + 1} of ${slides.length}`);
      b.addEventListener("click", () => show(i));
      if (dots) dots.appendChild(b);
      return b;
    });

    const stopVideo = () => {
      if (!video) return;
      video.pause();
      if (video.currentTime > 0) video.currentTime = 0;
    };

    const playVideo = () => {
      if (!video) return;
      if (video.currentTime > 0) video.currentTime = 0;
      const attempt = video.play();
      if (attempt && typeof attempt.catch === "function") attempt.catch(() => {});
    };

    const slideDelay = () => {
      if (video && slides[index] === videoSlide) {
        const duration = Number(video.duration);
        return Number.isFinite(duration) && duration > 0 ? Math.round(duration * 1000) + 350 : 11650;
      }
      return 5200;
    };

    // Every slide, the looping video included, advances on its own forever.
    const startTimer = () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => show(index + 1), slideDelay());
    };

    const show = (i) => {
      index = (i + slides.length) % slides.length;
      if (track) track.style.transform = `translateX(-${index * 100}%)`;
      buttons.forEach((b, n) => b.setAttribute("aria-current", String(n === index)));
      slides.forEach((s, n) => s.setAttribute("aria-hidden", String(n !== index)));
      if (count) count.textContent = `${pad(index + 1)} / ${pad(slides.length)}`;
      if (video) {
        if (slides[index] === videoSlide) playVideo();
        else stopVideo();
      }
      startTimer();
    };

    const step = (delta) => show(index + delta);

    if (prev) prev.addEventListener("click", () => step(-1));
    if (next) next.addEventListener("click", () => step(1));
    carousel.addEventListener("keydown", (event) => {
      if (event.key === "ArrowLeft") step(-1);
      if (event.key === "ArrowRight") step(1);
    });

    if (video) {
      video.addEventListener("loadedmetadata", () => {
        if (slides[index] === videoSlide) startTimer();
      });
      video.addEventListener("canplay", () => {
        if (slides[index] === videoSlide && video.paused) playVideo();
      });
    }

    show(0);
  }

  // ---------- Measured benchmark graph ----------

  const bench = document.querySelector("[data-bench]");
  if (bench) {
    const plot = bench.querySelector("[data-bench-plot]");
    const legend = bench.querySelector("[data-bench-legend]");
    const metrics = bench.querySelector("[data-bench-metrics]");
    const note = bench.querySelector("[data-bench-note]");
    const title = bench.querySelector("[data-bench-title]");
    const reducedMotion = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;

    const fmtInt = (n) => Math.round(Number(n)).toLocaleString("en-US");
    const fmtNum = (n, d) => Number(n).toLocaleString("en-US", { minimumFractionDigits: d, maximumFractionDigits: d });
    const fmtPct = (n, d = 1) => `${n > 0 ? "+" : n < 0 ? "−" : ""}${Math.abs(n).toFixed(d)}%`;
    const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

    const animate = () => {
      if (reducedMotion || !("IntersectionObserver" in window)) {
        bench.classList.add("is-live");
        return;
      }
      bench.classList.add("bench-anim");
      const observer = new IntersectionObserver(
        (entries) => {
          for (const entry of entries) {
            if (entry.isIntersecting) {
              bench.classList.add("is-live");
              observer.unobserve(entry.target);
            }
          }
        },
        { threshold: 0.28 },
      );
      observer.observe(bench);
    };

    // Round FPS axis with 4–7 clean tick lines.
    const buildScale = (lo, hi, target) => {
      const span = Math.max(hi - lo, 1);
      const pad = span * 0.1;
      const low = Math.max(0, lo - pad);
      const high = hi + pad;
      const exp0 = Math.floor(Math.log10((high - low) / target));
      let step = 1;
      let yMin = 0;
      let yMax = 1;
      outer: for (let e = exp0; e <= exp0 + 3; e++) {
        for (const m of [1, 2, 2.5, 5]) {
          const s = m * Math.pow(10, e);
          const a = Math.max(0, Math.floor(low / s) * s);
          const b = Math.ceil(high / s) * s;
          step = s;
          yMin = a;
          yMax = b;
          if ((b - a) / s <= target + 0.001) break outer;
        }
      }
      const ticks = [];
      const count = Math.round((yMax - yMin) / step);
      for (let i = 0; i <= count; i++) ticks.push(yMin + i * step);
      return { yMin, yMax, ticks };
    };

    // Monotone cubic interpolation: smooth through every measured second and
    // never overshoots between points.
    const smoothPath = (points) => {
      const n = points.length;
      if (!n) return "";
      if (n === 1) return `M ${points[0].x.toFixed(2)} ${points[0].y.toFixed(2)}`;
      const dx = [];
      const slopes = [];
      for (let i = 0; i < n - 1; i++) {
        dx.push(points[i + 1].x - points[i].x);
        slopes.push((points[i + 1].y - points[i].y) / dx[i]);
      }
      const tangents = new Array(n).fill(0);
      tangents[0] = slopes[0];
      tangents[n - 1] = slopes[n - 2];
      for (let i = 1; i < n - 1; i++) {
        if (slopes[i - 1] * slopes[i] <= 0) {
          tangents[i] = 0;
        } else {
          const w1 = 2 * dx[i] + dx[i - 1];
          const w2 = dx[i] + 2 * dx[i - 1];
          tangents[i] = (w1 + w2) / (w1 / slopes[i - 1] + w2 / slopes[i]);
        }
      }
      let d = `M ${points[0].x.toFixed(2)} ${points[0].y.toFixed(2)}`;
      for (let i = 0; i < n - 1; i++) {
        const h = dx[i] / 3;
        const c1x = points[i].x + h;
        const c1y = points[i].y + h * tangents[i];
        const c2x = points[i + 1].x - h;
        const c2y = points[i + 1].y - h * tangents[i + 1];
        d += ` C ${c1x.toFixed(2)} ${c1y.toFixed(2)}, ${c2x.toFixed(2)} ${c2y.toFixed(2)}, ${points[i + 1].x.toFixed(2)} ${points[i + 1].y.toFixed(2)}`;
      }
      return d;
    };

    const render = (data) => {
      const miden = data.runs && data.runs.miden;
      const boot = data.runs && data.runs.bootstrapper;
      if (data.measured !== true || !miden || !boot) throw new Error("Benchmark data is not a measured capture.");
      const a = miden.per_second_fps;
      const b = boot.per_second_fps;
      if (!Array.isArray(a) || !Array.isArray(b) || a.length < 2 || a.length !== b.length) throw new Error("Benchmark series are missing.");
      const n = a.length;
      const duration = Number(data.duration_seconds) || n;

      if (legend) {
        legend.innerHTML = [miden, boot]
          .map(
            (run, i) =>
              `<span class="legend-pill"><i class="legend-dot legend-dot-${i === 0 ? "miden" : "boot"}" aria-hidden="true"></i>${esc(run.name)} <b class="${i === 0 ? "c-green" : "c-red"}">${fmtInt(run.avg_fps)} FPS avg</b></span>`,
          )
          .join("");
      }
      if (title) title.textContent = `Miden vs Bootstrapper over a ${duration} s session`;

      const cards = [
        {
          label: "Average FPS",
          hint: "higher is better",
          m: fmtInt(miden.avg_fps),
          b: fmtInt(boot.avg_fps),
          unit: "",
          delta: ((miden.avg_fps - boot.avg_fps) / boot.avg_fps) * 100,
          good: miden.avg_fps >= boot.avg_fps,
        },
        {
          label: "1% low FPS",
          hint: "higher is better",
          m: fmtInt(miden.fps_1pct_low),
          b: fmtInt(boot.fps_1pct_low),
          unit: "",
          delta: ((miden.fps_1pct_low - boot.fps_1pct_low) / boot.fps_1pct_low) * 100,
          good: miden.fps_1pct_low >= boot.fps_1pct_low,
        },
        {
          label: "Frame time",
          hint: "lower is better",
          m: fmtNum(miden.avg_frame_ms, 2),
          b: fmtNum(boot.avg_frame_ms, 2),
          unit: "ms",
          delta: ((miden.avg_frame_ms - boot.avg_frame_ms) / boot.avg_frame_ms) * 100,
          good: miden.avg_frame_ms <= boot.avg_frame_ms,
        },
      ];
      if (metrics) {
        metrics.innerHTML = cards
          .map(
            (card) => `<div class="bench-metric">
              <span class="bench-metric-label">${card.label} <em>${card.hint}</em></span>
              <div class="bench-pair"><strong class="c-green">${card.m}${card.unit ? `<small>${card.unit}</small>` : ""}</strong><span class="bench-vs">vs</span><b class="c-red">${card.b}${card.unit ? `<small>${card.unit}</small>` : ""}</b><span class="bench-delta ${card.good ? "is-good" : "is-weak"}">${fmtPct(card.delta)}</span></div>
              <small>Miden vs Bootstrapper · measured</small>
            </div>`,
          )
          .join("");
      }

      const vals = a.concat(b);
      const { yMin, yMax, ticks } = buildScale(Math.min(...vals), Math.max(...vals), 6);
      const W = 920;
      const H = 316;
      const left = 62;
      const right = 890;
      const top = 22;
      const bottom = 248;
      const plotWidth = right - left;
      const xAt = (i) => left + (i / (n - 1)) * plotWidth;
      const yAt = (fps) => top + ((yMax - fps) / (yMax - yMin)) * (bottom - top);
      const pointsA = a.map((v, i) => ({ x: xAt(i), y: yAt(v) }));
      const pointsB = b.map((v, i) => ({ x: xAt(i), y: yAt(v) }));
      const pathA = smoothPath(pointsA);
      const pathB = smoothPath(pointsB);
      const area = `${pathA} L ${pointsA[n - 1].x.toFixed(2)} ${bottom.toFixed(2)} L ${pointsA[0].x.toFixed(2)} ${bottom.toFixed(2)} Z`;

      const grid = ticks
        .map((tick) => {
          const y = yAt(tick).toFixed(2);
          return `<line x1="${left}" y1="${y}" x2="${right}" y2="${y}"${tick === ticks[0] ? ' class="bench-base"' : ""} /><text x="${left - 12}" y="${(yAt(tick) + 4).toFixed(2)}" text-anchor="end">${fmtInt(tick)}</text>`;
        })
        .join("");
      const xticks = [0, 0.25, 0.5, 0.75, 1].map((f) => f * duration);
      const xgrid = xticks
        .map((t) => {
          const x = (left + (t / duration) * plotWidth).toFixed(2);
          const anchor = t === 0 ? "start" : t === duration ? "end" : "middle";
          return `<line class="bench-vgrid" x1="${x}" y1="${top}" x2="${x}" y2="${bottom}" /><text x="${x}" y="${bottom + 24}" text-anchor="${anchor}">${fmtInt(t)} s</text>`;
        })
        .join("");

      // End labels sit beside their own endpoint; if the two endpoints are
      // close, one label moves above and the other below so they never overlap.
      let labelMidenY = pointsA[n - 1].y - 12;
      let labelBootY = pointsB[n - 1].y - 12;
      if (Math.abs(labelMidenY - labelBootY) < 18) {
        if (pointsA[n - 1].y <= pointsB[n - 1].y) {
          labelMidenY = pointsA[n - 1].y - 12;
          labelBootY = pointsB[n - 1].y + 20;
        } else {
          labelBootY = pointsB[n - 1].y - 12;
          labelMidenY = pointsA[n - 1].y + 20;
        }
      }
      const clampLabel = (y) => Math.min(bottom - 4, Math.max(top + 13, y));
      labelMidenY = clampLabel(labelMidenY);
      labelBootY = clampLabel(labelBootY);

      const graphTitle = `Measured performance comparison: Miden vs Bootstrapper frame rate over ${duration} seconds`;
      const graphDesc = `Measured on this PC over ${duration} seconds in ${data.game || "Roblox"}. Miden averages ${fmtInt(miden.avg_fps)} frames per second with a 1% low of ${fmtInt(miden.fps_1pct_low)}. Bootstrapper averages ${fmtInt(boot.avg_fps)} frames per second with a 1% low of ${fmtInt(boot.fps_1pct_low)}. Higher is better.`;
      if (plot) {
        plot.setAttribute("aria-label", `${graphTitle}. Use the left and right arrow keys to read each second.`);
        plot.innerHTML = `<svg viewBox="0 0 ${W} ${H}" role="img" aria-labelledby="bench-graph-title bench-graph-desc">
          <title id="bench-graph-title">${esc(graphTitle)}</title>
          <desc id="bench-graph-desc">${esc(graphDesc)}</desc>
          <defs>
            <linearGradient id="bench-fill" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0" stop-color="#5ad98a" stop-opacity="0.24" />
              <stop offset="1" stop-color="#5ad98a" stop-opacity="0" />
            </linearGradient>
            <linearGradient id="bench-stroke" x1="0" y1="0" x2="1" y2="0">
              <stop offset="0" stop-color="#5ad98a" />
              <stop offset="1" stop-color="#8fe3d0" />
            </linearGradient>
          </defs>
          <g class="bench-grid" aria-hidden="true">
            ${xgrid}
            ${grid}
            <text class="bench-axis" x="16" y="${(top + bottom) / 2}" transform="rotate(-90 16 ${(top + bottom) / 2})" text-anchor="middle">FPS · higher is better</text>
            <text class="bench-axis" x="${(left + right) / 2}" y="${H - 8}" text-anchor="middle">Time in game · seconds</text>
          </g>
          <path class="bench-area" d="${area}" />
          <path class="bench-line bench-line-boot" pathLength="1" d="${pathB}" />
          <path class="bench-line bench-line-miden" pathLength="1" d="${pathA}" />
          <g class="bench-ending">
            <circle class="bench-halo" cx="${pointsA[n - 1].x.toFixed(2)}" cy="${pointsA[n - 1].y.toFixed(2)}" r="10" />
            <circle class="bench-dot bench-dot-miden" cx="${pointsA[n - 1].x.toFixed(2)}" cy="${pointsA[n - 1].y.toFixed(2)}" r="5.5" />
            <circle class="bench-dot bench-dot-boot" cx="${pointsB[n - 1].x.toFixed(2)}" cy="${pointsB[n - 1].y.toFixed(2)}" r="4.5" />
            <text class="bench-end-label label-miden" x="${right - 8}" y="${labelMidenY.toFixed(2)}" text-anchor="end">Miden ${fmtInt(a[n - 1])}</text>
            <text class="bench-end-label label-boot" x="${right - 8}" y="${labelBootY.toFixed(2)}" text-anchor="end">Bootstrapper ${fmtInt(b[n - 1])}</text>
          </g>
          <g class="bench-hover" data-bench-hover style="display:none">
            <line class="bench-cross" x1="0" y1="${top}" x2="0" y2="${bottom}" />
            <circle class="bench-hover-dot bench-dot-miden" r="5" />
            <circle class="bench-hover-dot bench-dot-boot" r="4" />
            <rect class="bench-tip-bg" width="178" height="64" rx="10" />
            <text class="bench-tip-title" x="14" y="19"></text>
            <text class="bench-tip-miden" x="14" y="37"></text>
            <text class="bench-tip-boot" x="14" y="54"></text>
          </g>
        </svg>`;
      }

      const facts = [data.game, data.roblox_version ? `Roblox ${data.roblox_version}` : "", data.fps_cap ? `${data.fps_cap} FPS cap` : "", data.system && data.system.gpu ? data.system.gpu : ""]
        .filter(Boolean)
        .join(" · ");
      if (note) {
        note.innerHTML = `<strong>Measured, not illustrative.</strong> ${duration} s per run on this PC${facts ? ` (${esc(facts)})` : ""}. ${esc(data.method || "")} ${esc(data.protocol || "")} Your results depend on your PC.`;
      }

      const svg = plot && plot.querySelector("svg");
      const hover = svg && svg.querySelector("[data-bench-hover]");
      if (svg && hover) {
        const cross = hover.querySelector(".bench-cross");
        const dotA = hover.querySelector(".bench-dot-miden");
        const dotB = hover.querySelector(".bench-dot-boot");
        const tip = hover.querySelector(".bench-tip-bg");
        const tipTitle = hover.querySelector(".bench-tip-title");
        const tipA = hover.querySelector(".bench-tip-miden");
        const tipB = hover.querySelector(".bench-tip-boot");
        let active = -1;
        const hide = () => {
          active = -1;
          hover.style.display = "none";
        };
        const show = (index) => {
          const i = Math.max(0, Math.min(n - 1, index));
          active = i;
          hover.style.display = "";
          const x = xAt(i).toFixed(2);
          cross.setAttribute("x1", x);
          cross.setAttribute("x2", x);
          dotA.setAttribute("cx", x);
          dotA.setAttribute("cy", pointsA[i].y.toFixed(2));
          dotB.setAttribute("cx", x);
          dotB.setAttribute("cy", pointsB[i].y.toFixed(2));
          const boxW = 178;
          const boxH = 64;
          let bx = xAt(i) + 12;
          if (bx + boxW > right - 2) bx = xAt(i) - 12 - boxW;
          bx = Math.max(left + 2, bx);
          const by = Math.min(bottom - boxH, top + 6);
          tip.setAttribute("x", bx.toFixed(2));
          tip.setAttribute("y", by.toFixed(2));
          tipTitle.setAttribute("x", (bx + 12).toFixed(2));
          tipTitle.setAttribute("y", (by + 19).toFixed(2));
          tipA.setAttribute("x", (bx + 12).toFixed(2));
          tipA.setAttribute("y", (by + 37).toFixed(2));
          tipB.setAttribute("x", (bx + 12).toFixed(2));
          tipB.setAttribute("y", (by + 54).toFixed(2));
          tipTitle.textContent = `t = ${i}–${i + 1} s`;
          tipA.textContent = `Miden ${fmtInt(a[i])} FPS`;
          tipB.textContent = `Bootstrapper ${fmtInt(b[i])} FPS`;
        };
        svg.addEventListener("pointermove", (event) => {
          const rect = svg.getBoundingClientRect();
          const vx = ((event.clientX - rect.left) / rect.width) * W;
          const t = (vx - left) / plotWidth;
          if (t < -0.02 || t > 1.02) {
            hide();
            return;
          }
          show(Math.round(t * (n - 1)));
        });
        svg.addEventListener("pointerleave", hide);
        if (plot) {
          plot.addEventListener("keydown", (event) => {
            if (["ArrowRight", "ArrowLeft", "Home", "End"].includes(event.key)) {
              event.preventDefault();
              let next = active < 0 ? n - 1 : active;
              if (event.key === "ArrowRight") next += 1;
              if (event.key === "ArrowLeft") next -= 1;
              if (event.key === "Home") next = 0;
              if (event.key === "End") next = n - 1;
              show(next);
            } else if (event.key === "Escape") {
              hide();
            }
          });
          plot.addEventListener("blur", hide);
        }
      }
      animate();
    };

    fetch("./benchmark.json")
      .then((response) => {
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        return response.json();
      })
      .then(render)
      .catch(() => {
        if (note) note.textContent = "The measured benchmark capture could not load. Open the page from the site folder so benchmark.json is available.";
        if (plot) plot.innerHTML = '<p class="bench-error">Measured benchmark data is unavailable.</p>';
        if (legend) legend.innerHTML = "";
        if (metrics) metrics.innerHTML = "";
      });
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
