// Quota site: halftone wallpaper, copy buttons, the hero popup, GitHub numbers.
(() => {

  /* ---------- Halftone wallpaper ----------
     One fixed canvas behind the whole page: a strict square grid of dots,
     every dot the same size and the same distance apart, snapped to whole
     device pixels so none blur or drift between neighbours. Only brightness
     varies, smoothly: soft glows down the page and the Quota ring around
     the hero popup (62% bright, like the tray icon). Quieter behind the hero
     copy so the text stays legible.
     It holds still. A background is on screen the whole visit, so per the
     animation rules it does not move; it only redraws on scroll and resize
     to stay fixed to the page. */

  const LEVELS = 8;
  const DOT = [255, 214, 150]; // warm sun on the orange
  const fills = Array.from({ length: LEVELS }, (_, i) => {
    const a = 0.1 + (0.8 * i) / (LEVELS - 1);
    return `rgba(${DOT[0]},${DOT[1]},${DOT[2]},${a.toFixed(3)})`;
  });
  const smooth = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };

  function halftone(canvas) {
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const popup = document.querySelector(".hero-app .popup");
    const copy = document.querySelector(".hero-copy");
    let W = 0, H = 0, D = 0, dpr = 1, step = 12, size = 2;
    let ring = null, quiet = null, queued = false;

    function measure() {
      const sy = window.scrollY;
      D = document.documentElement.scrollHeight;
      ring = null; quiet = null;
      if (popup) {
        // Measure without the entrance transform, so the ring is centred on
        // where the popup comes to rest.
        const r = popup.getBoundingClientRect();
        const R = Math.max(r.width, r.height) * 0.78;
        ring = { x: r.left + r.width / 2, y: r.top + sy + r.height / 2, R, band: R * 0.1 };
      }
      if (copy) {
        const r = copy.getBoundingClientRect();
        quiet = { l: r.left - 24, r: r.right + 24, t: r.top + sy - 24, b: r.bottom + sy + 24 };
      }
    }

    function layout() {
      dpr = Math.min(window.devicePixelRatio || 1, 2);
      W = window.innerWidth; H = window.innerHeight;
      canvas.width = Math.round(W * dpr); canvas.height = Math.round(H * dpr);
      // Whole device pixels: every gap and every dot identical.
      step = Math.round((W < 600 ? 10 : 12) * dpr);
      size = Math.max(1, Math.round(2 * dpr));
      measure();
    }

    // Brightness 0..1 at a point in page CSS pixels.
    function field(x, y) {
      let v = 0;
      const r = Math.max(W * 0.32, 340);
      const glows = [[0.84, 0.05], [0.1, 0.3], [0.9, 0.58], [0.14, 0.86]];
      for (const [gx, gy] of glows) {
        const dx = x - gx * W, dy = y - gy * D;
        v = Math.max(v, 0.55 * Math.exp(-(dx * dx + dy * dy) / (r * r)));
      }
      if (ring) {
        const dx = x - ring.x, dy = y - ring.y;
        const k = (Math.sqrt(dx * dx + dy * dy) - ring.R) / ring.band;
        if (k > -2.5 && k < 2.5) {
          let a = Math.atan2(dx, -dy) / (Math.PI * 2); if (a < 0) a += 1;
          v = Math.max(v, Math.exp(-k * k) * (a < 0.62 ? 1 : 0.3));
        }
      }
      if (quiet && y > quiet.t - 80 && y < quiet.b + 80) {
        const inX = Math.min(smooth(quiet.l - 80, quiet.l, x), 1 - smooth(quiet.r, quiet.r + 80, x));
        const inY = Math.min(smooth(quiet.t - 80, quiet.t, y), 1 - smooth(quiet.b, quiet.b + 80, y));
        v *= 1 - 0.8 * Math.min(inX, inY);
      }
      return v;
    }

    function draw() {
      queued = false;
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      const sy = Math.round(window.scrollY * dpr); // page offset in device px
      const paths = Array.from({ length: LEVELS }, () => new Path2D());
      const half = Math.floor(step / 2);
      const firstRow = Math.floor(sy / step);
      const rows = Math.ceil(canvas.height / step) + 1;
      const cols = Math.ceil(canvas.width / step) + 1;
      for (let r = 0; r < rows; r++) {
        const py = (firstRow + r) * step + half;   // page y, device px
        const y = py - sy;                         // screen y, device px
        for (let c = 0; c < cols; c++) {
          const x = c * step + half;
          const v = field(x / dpr, py / dpr);
          const lvl = Math.min(LEVELS - 1, Math.round(v * (LEVELS - 1)));
          paths[lvl].rect(x - (size >> 1), y - (size >> 1), size, size);
        }
      }
      for (let i = 0; i < LEVELS; i++) { ctx.fillStyle = fills[i]; ctx.fill(paths[i]); }
    }
    const redraw = () => { if (!queued) { queued = true; requestAnimationFrame(draw); } };

    layout(); draw();
    window.addEventListener("resize", () => { layout(); redraw(); });
    window.addEventListener("scroll", redraw, { passive: true });
    window.addEventListener("load", () => { measure(); redraw(); });
    // The popup rises into place; measure again once it has settled.
    setTimeout(() => { measure(); redraw(); }, 1100);
  }

  /* ---------- Copy buttons ---------- */

  function copies() {
    document.querySelectorAll("[data-copy]").forEach((btn) => {
      const label = btn.getAttribute("aria-label");
      let timer = 0;
      btn.addEventListener("click", async () => {
        try { await navigator.clipboard.writeText(btn.dataset.copy); } catch { return; }
        btn.setAttribute("data-copied", "");
        btn.setAttribute("aria-label", "Copied");
        clearTimeout(timer);
        timer = setTimeout(() => { btn.removeAttribute("data-copied"); btn.setAttribute("aria-label", label); }, 1600);
      });
    });
  }

  /* ---------- Hero popup: a row opens its limits, one at a time ---------- */

  function heroRows() {
    const rows = [...document.querySelectorAll(".hero-app button.prow")];
    rows.forEach((row) => row.addEventListener("click", () => {
      const open = row.getAttribute("aria-expanded") !== "true";
      rows.forEach((r) => r.setAttribute("aria-expanded", String(r === row && open)));
    }));
  }

  /* ---------- GitHub numbers: stars and installer downloads ----------
     Read from GitHub's public API. Nothing shows until a real number
     arrives; if the request fails or is rate limited, it stays hidden. */

  const REPO = "https://api.github.com/repos/Abiram08/quota";

  async function githubStats() {
    const show = (selector, text) => document.querySelectorAll(selector).forEach((el) => { el.textContent = text; el.hidden = false; });
    const get = async (url) => { const r = await fetch(url); if (!r.ok) throw new Error(r.status); return r.json(); };
    const short = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });

    get(REPO).then((repo) => {
      if (Number.isInteger(repo.stargazers_count)) show("[data-stars]", short.format(repo.stargazers_count));
    }).catch(() => {});

    if (!document.querySelector("[data-downloads]")) return;
    get(`${REPO}/releases?per_page=100`).then((releases) => {
      // The installer and the portable zip; checksum files are not downloads of Quota.
      const n = releases.flatMap((r) => r.assets).filter((a) => /\.(exe|zip)$/i.test(a.name))
        .reduce((sum, a) => sum + a.download_count, 0);
      if (n > 0) show("[data-downloads]", ` · ${short.format(n)} download${n === 1 ? "" : "s"}`);
    }).catch(() => {});
  }

  document.querySelectorAll("canvas.halftone").forEach(halftone);
  copies();
  heroRows();
  githubStats();
})();
