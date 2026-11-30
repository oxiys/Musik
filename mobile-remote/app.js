(() => {
  const TOKEN_KEY = "musik_connect_token";

  const ICONS = {
    play: '<path d="M7.5 4.8C7.5 3.6 8.8 2.9 9.8 3.5L20.2 10.7C21.1 11.3 21.1 12.7 20.2 13.3L9.8 20.5C8.8 21.1 7.5 20.4 7.5 19.2Z" fill="currentColor"/>',
    pause: '<path d="M6.5 4.5C6.5 3.7 7.2 3 8 3H9.5C10.3 3 11 3.7 11 4.5V19.5C11 20.3 10.3 21 9.5 21H8C7.2 21 6.5 20.3 6.5 19.5ZM13 4.5C13 3.7 13.7 3 14.5 3H16C16.8 3 17.5 3.7 17.5 4.5V19.5C17.5 20.3 16.8 21 16 21H14.5C13.7 21 13 20.3 13 19.5Z" fill="currentColor"/>',
    heart: '<path d="M12 20.4S3.5 15.2 3.5 9.1C3.5 6.1 5.8 4 8.4 4c1.7 0 2.9.9 3.6 2.1.7-1.2 1.9-2.1 3.6-2.1 2.6 0 4.9 2.1 4.9 5.1 0 6.1-8.5 11.3-8.5 11.3Z" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/>',
    heartFilled: '<path d="M12 21S3 15.5 3 9C3 5.8 5.5 3.5 8.4 3.5c1.8 0 3 1 3.6 2.2.6-1.2 1.8-2.2 3.6-2.2 2.9 0 5.4 2.3 5.4 5.5 0 6.5-9 12-9 12Z" fill="currentColor"/>',
    repeat: '<path d="M17 3.5 20.5 6.5 17 9.5M3.5 11.5v-2c0-1.7 1.3-3 3-3H20M7 20.5 3.5 17.5 7 14.5M20.5 12.5v2c0 1.7-1.3 3-3 3H4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>',
    repeatOne: '<path d="M17 3.5 20.5 6.5 17 9.5M3.5 11.5v-2c0-1.7 1.3-3 3-3H20M7 20.5 3.5 17.5 7 14.5M20.5 12.5v2c0 1.7-1.3 3-3 3H4M12 9.5v5M10.8 10.6 12 9.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>',
    vol: '<path d="M3 9.5c0-.6.4-1 1-1h3.2l4.6-4.1c.6-.5 1.5-.1 1.5.7v13.8c0 .8-.9 1.2-1.5.7l-4.6-4.1H4c-.6 0-1-.4-1-1v-5Z" fill="currentColor"/><path d="M16.5 8.8c1.3 1.3 1.3 5.1 0 6.4M19.3 6.2c2.5 2.7 2.5 8.9 0 11.6" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"/>',
    volMute: '<path d="M3 9.5c0-.6.4-1 1-1h3.2l4.6-4.1c.6-.5 1.5-.1 1.5.7v13.8c0 .8-.9 1.2-1.5.7l-4.6-4.1H4c-.6 0-1-.4-1-1v-5Z" fill="currentColor"/><path d="M16.5 9.2 21 14.8M21 9.2l-4.5 5.6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>',
    playNext: '<path d="M4 6.5h10M4 12h8M4 17.5h8M16 11l4.5 3-4.5 3Z" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/>',
    plus: '<path d="M12 5v14M5 12h14" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"/>',
    trash: '<path d="M4.5 6.5h15M9.5 4h5M6.5 6.5l1 12.5c.1.8.8 1.5 1.6 1.5h5.8c.8 0 1.5-.7 1.6-1.5l1-12.5" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/>',
  };

  let token = extractInitialToken();
  let ws = null;
  let reconnectTimer = null;
  let reconnectDelay = 600;
  let state = null;
  let stateReceivedAt = 0;
  let activeTab = "player";
  let activeQueueSub = "queue";
  let activeLibSub = "liked";
  let searchFilter = "all";
  let searchDebounce = null;
  let libraryData = null;
  let draggingSeek = false;
  let dragSeekRatio = 0;
  let draggingVol = false;
  let lastLyricsKey = "";
  let lastActiveLyric = -1;
  let currentCollection = null;
  let toastTimer = null;

  const $ = (id) => document.getElementById(id);

  function extractInitialToken() {
    const params = new URLSearchParams(window.location.search);
    const fromUrl = params.get("token");
    if (fromUrl && fromUrl.trim()) {
      const clean = fromUrl.trim();
      localStorage.setItem(TOKEN_KEY, clean);
      params.delete("token");
      const nextUrl = window.location.pathname + (params.toString() ? "?" + params.toString() : "");
      window.history.replaceState({}, "", nextUrl);
      return clean;
    }
    return localStorage.getItem(TOKEN_KEY) || "";
  }

  function haptic() {
    if (navigator.vibrate) navigator.vibrate(8);
  }

  function showToast(msg) {
    const el = $("toast");
    el.textContent = msg;
    el.classList.remove("hidden");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.add("hidden"), 2200);
  }

  function fmtTime(ms) {
    const total = Math.max(0, Math.floor(ms / 1000));
    const m = Math.floor(total / 60);
    const s = total % 60;
    return `${m}:${s < 10 ? "0" : ""}${s}`;
  }

  function artistText(track) {
    if (!track) return "";
    if (typeof track.artist === "string") return track.artist;
    if (Array.isArray(track.artists) && track.artists.length > 0) {
      return track.artists.map((a) => a.name).join(", ");
    }
    return "";
  }

  function thumbUrl(track) {
    if (!track) return "/icon-192.png";
    return track.thumb_url || track.thumb || "/icon-192.png";
  }

  function setStatus(kind, text) {
    const dot = $("status-dot");
    dot.classList.remove("connected", "offline");
    if (kind === "connected") dot.classList.add("connected");
    if (kind === "offline") dot.classList.add("offline");
    if (text) $("device-name").textContent = text;
  }

  function showAuth(message) {
    if (message) $("auth-msg").textContent = message;
    $("auth-token-input").value = "";
    $("auth-overlay").classList.remove("hidden");
  }

  function hideAuth() {
    $("auth-overlay").classList.add("hidden");
  }

  function sendCmd(payload) {
    haptic();
    if (ws && ws.readyState === WebSocket.OPEN) {
      ws.send(JSON.stringify(payload));
      return;
    }
    if (!token) {
      showAuth();
      return;
    }
    fetch(`/api/command?token=${encodeURIComponent(token)}`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    }).catch(() => showToast("PC non raggiungibile"));
  }

  async function apiGet(path) {
    const sep = path.includes("?") ? "&" : "?";
    const resp = await fetch(`${path}${sep}token=${encodeURIComponent(token)}`);
    if (resp.status === 401) {
      showAuth("Token scaduto o non valido. Scansiona di nuovo il QR code su Musik PC.");
      throw new Error("unauthorized");
    }
    if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
    return resp.json();
  }

  function connectWs() {
    clearTimeout(reconnectTimer);
    if (!token) {
      setStatus("offline", "Non abbinato");
      showAuth();
      return;
    }
    if (ws) {
      try { ws.close(); } catch (_) {}
      ws = null;
    }
    setStatus("connecting", state ? state.device_name : "Connessione…");
    const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
    const url = `${proto}//${window.location.host}/ws?token=${encodeURIComponent(token)}`;
    const sock = new WebSocket(url);
    ws = sock;

    sock.onopen = () => {
      reconnectDelay = 600;
      hideAuth();
      setStatus("connected", state ? state.device_name : "Musik Desktop");
    };

    sock.onmessage = (ev) => {
      try {
        const msg = JSON.parse(ev.data);
        if (msg.type === "auth_revoked") {
          localStorage.removeItem(TOKEN_KEY);
          token = "";
          setStatus("offline", "Abbinamento revocato");
          showAuth("Il codice è stato rigenerato sul PC. Scansiona il nuovo QR code nelle Impostazioni.");
          return;
        }
        if (msg.type === "state" && msg.state) {
          state = msg.state;
          stateReceivedAt = performance.now();
          renderState();
        }
      } catch (_) {}
    };

    sock.onclose = () => {
      if (ws !== sock) return;
      ws = null;
      if (!token) return;
      setStatus("offline", "Riconnessione…");
      reconnectTimer = setTimeout(connectWs, reconnectDelay);
      reconnectDelay = Math.min(5000, Math.round(reconnectDelay * 1.5));
    };

    sock.onerror = () => {
      // Check if token was rejected (401) via REST probe
      fetch(`/api/state?token=${encodeURIComponent(token)}`).then((r) => {
        if (r.status === 401) {
          localStorage.removeItem(TOKEN_KEY);
          token = "";
          showAuth("Token non valido. Scansiona il QR code nelle Impostazioni di Musik PC.");
        }
      }).catch(() => {});
    };
  }

  function livePosMs() {
    if (!state) return 0;
    let pos = state.pos_ms || 0;
    if (state.play_state === "playing") {
      pos += Math.max(0, performance.now() - stateReceivedAt);
    }
    if (state.dur_ms > 0) pos = Math.min(pos, state.dur_ms);
    return pos;
  }

  function renderState() {
    if (!state) return;
    setStatus("connected", state.device_name || "Musik Desktop");

    // Dynamic accent from PC cover
    if (Array.isArray(state.accent) && state.accent.length === 3) {
      document.documentElement.style.setProperty("--accent-r", state.accent[0]);
      document.documentElement.style.setProperty("--accent-g", state.accent[1]);
      document.documentElement.style.setProperty("--accent-b", state.accent[2]);
    }

    const np = state.now_playing;
    const isPlaying = state.play_state === "playing";
    const playIntent = state.play_when_ready || isPlaying;

    $("np-title").textContent = np ? np.title : "Nessun brano";
    $("np-artist").textContent =
      state.play_state === "loading" ? "Caricamento…" :
      state.play_state === "buffering" ? "Buffering…" :
      np ? np.artist : "Scegli qualcosa da ascoltare";

    const coverImg = $("cover-img");
    const coverPlaceholder = $("cover-placeholder");
    const coverCard = $("cover-card");
    coverCard.classList.toggle("playing", isPlaying);

    if (np && np.cover_url) {
      if (coverImg.src !== np.cover_url) coverImg.src = np.cover_url;
      coverImg.classList.remove("hidden");
      coverPlaceholder.classList.add("hidden");
    } else {
      coverImg.classList.add("hidden");
      coverPlaceholder.classList.remove("hidden");
    }

    // Mini bar sync
    $("mini-title").textContent = np ? np.title : "Nessun brano";
    $("mini-artist").textContent = np ? np.artist : "";
    $("mini-cover").src = np && np.thumb_url ? np.thumb_url : "/icon-192.png";
    $("mini-bar").classList.toggle("hidden", activeTab === "player" || !np);

    // Buttons
    const playIcon = playIntent ? ICONS.pause : ICONS.play;
    $("icon-play").innerHTML = playIcon;
    $("mini-icon-play").innerHTML = playIcon;

    $("icon-like").innerHTML = state.liked ? ICONS.heartFilled : ICONS.heart;
    $("btn-like").classList.toggle("active", !!state.liked);

    $("btn-shuffle").classList.toggle("active", !!state.shuffle);
    $("btn-repeat").classList.toggle("active", state.repeat !== "off");
    $("icon-repeat").innerHTML = state.repeat === "one" ? ICONS.repeatOne : ICONS.repeat;

    // Codec & audio pill
    $("codec-badge").textContent = state.codec_badge || "";
    const audioActive = state.sleep_timer_active || (state.eq_preset && state.eq_preset !== 0);
    $("btn-audio-sheet").classList.toggle("active", !!audioActive);
    $("audio-pill-label").textContent = state.sleep_timer_active && state.sleep_timer_label
      ? state.sleep_timer_label
      : "Audio";
    $("sheet-timer-label").textContent = state.sleep_timer_active ? state.sleep_timer_label : "";

    // Sync EQ & Sleep Timer pills
    document.querySelectorAll("#eq-pills .pill").forEach((b) => {
      b.classList.toggle("active", Number(b.dataset.eq) === state.eq_preset);
    });
    document.querySelectorAll("#timer-pills .pill").forEach((b) => {
      b.classList.toggle("active", Number(b.dataset.timer) === state.sleep_timer_mode);
    });

    // Volume
    if (!draggingVol) {
      const vol = state.muted ? 0 : Math.max(0, Math.min(1, state.volume || 0));
      $("vol-fill").style.width = `${Math.round(vol * 100)}%`;
      $("vol-pct").textContent = state.muted ? "Muto" : `${Math.round(vol * 100)}%`;
    }
    $("icon-vol").innerHTML = (state.muted || state.volume <= 0.01) ? ICONS.volMute : ICONS.vol;

    // Queue & Lyrics
    renderQueue();
    renderLyrics();
    syncMediaSession();
  }

  function syncMediaSession() {
    if (!("mediaSession" in navigator) || !state || !state.now_playing) return;
    try {
      navigator.mediaSession.metadata = new MediaMetadata({
        title: state.now_playing.title,
        artist: state.now_playing.artist,
        album: state.now_playing.album || "Musik",
        artwork: state.now_playing.cover_url ? [{ src: state.now_playing.cover_url }] : [],
      });
    } catch (_) {}
  }

  function renderQueue() {
    const items = state.queue || [];
    $("queue-count").textContent = items.length > 0 ? `(${items.length})` : "";
    const list = $("queue-list");
    if (items.length === 0) {
      list.innerHTML = '<div class="empty-hint">La coda di riproduzione è vuota.</div>';
      return;
    }
    list.innerHTML = "";
    items.forEach((t, idx) => {
      const row = document.createElement("div");
      row.className = "track-row" + (state.queue_index === idx ? " playing" : "");
      row.innerHTML = `
        <img class="row-thumb" src="${escapeAttr(thumbUrl(t))}" alt="" loading="lazy" />
        <div class="row-info">
          <div class="row-title">${escapeHtml(t.title)}</div>
          <div class="row-sub">${escapeHtml(t.artist)}</div>
        </div>
        <div class="row-actions">
          <button class="row-act-btn" data-rm="${idx}" aria-label="Rimuovi">
            <svg viewBox="0 0 24 24" class="ic">${ICONS.trash}</svg>
          </button>
        </div>`;
      row.addEventListener("click", (e) => {
        if (e.target.closest("[data-rm]")) {
          e.stopPropagation();
          sendCmd({ cmd: "remove_queue_item", index: idx });
          return;
        }
        sendCmd({ cmd: "play_queue_index", index: idx });
      });
      list.appendChild(row);
    });
  }

  function renderLyrics() {
    const key = `${state.now_playing ? state.now_playing.id : ""}:${state.lyrics_kind}:${(state.lyrics_lines || []).length}:${(state.lyrics_plain || "").length}`;
    const body = $("lyrics-body");
    const meta = $("lyrics-meta");

    if (key !== lastLyricsKey) {
      lastLyricsKey = key;
      lastActiveLyric = -1;
      if (state.lyrics_kind === "synced" && state.lyrics_lines && state.lyrics_lines.length > 0) {
        meta.textContent = `Testo sincronizzato${state.lyrics_provider ? " · " + state.lyrics_provider : ""} · Tocca una riga per saltare`;
        body.innerHTML = "";
        state.lyrics_lines.forEach((line, idx) => {
          const el = document.createElement("div");
          el.className = "lyric-line";
          el.dataset.idx = idx;
          el.textContent = line.text || "♪";
          el.addEventListener("click", () => {
            sendCmd({ cmd: "seek_ms", ms: line.start_ms });
          });
          body.appendChild(el);
        });
      } else if (state.lyrics_kind === "plain" && state.lyrics_plain) {
        meta.textContent = `Testo non sincronizzato${state.lyrics_provider ? " · " + state.lyrics_provider : ""}`;
        body.innerHTML = `<div class="lyrics-plain">${escapeHtml(state.lyrics_plain)}</div>`;
      } else {
        meta.textContent = "";
        body.innerHTML = '<div class="empty-hint">Nessun testo disponibile per questo brano.</div>';
      }
    }

    if (state.lyrics_kind === "synced" && state.lyrics_active_index !== lastActiveLyric) {
      lastActiveLyric = state.lyrics_active_index;
      const lines = body.querySelectorAll(".lyric-line");
      lines.forEach((el, idx) => {
        el.classList.toggle("active", idx === lastActiveLyric);
        el.classList.toggle("past", idx < lastActiveLyric);
      });
      if (activeTab === "queue" && activeQueueSub === "lyrics" && lastActiveLyric >= 0 && lines[lastActiveLyric]) {
        lines[lastActiveLyric].scrollIntoView({ behavior: "smooth", block: "center" });
      }
    }
  }

  // Smooth 60fps progress loop
  function tickProgress() {
    if (state) {
      const dur = state.dur_ms || 0;
      const pos = draggingSeek ? Math.round(dragSeekRatio * dur) : livePosMs();
      const ratio = dur > 0 ? Math.max(0, Math.min(1, pos / dur)) : 0;
      const pct = `${(ratio * 100).toFixed(2)}%`;
      $("seek-fill").style.width = pct;
      $("seek-thumb").style.left = pct;
      $("mini-progress").style.width = pct;
      $("time-pos").textContent = fmtTime(pos);
      $("time-rem").textContent = dur > 0 ? `-${fmtTime(Math.max(0, dur - pos))}` : "-0:00";
    }
    requestAnimationFrame(tickProgress);
  }

  // ---- SEARCH ----
  async function runSearch() {
    const q = $("search-input").value.trim();
    const box = $("search-results");
    if (!q) {
      box.innerHTML = '<div class="empty-hint">Cerca un brano o un album per riprodurlo subito sul PC.</div>';
      return;
    }
    box.innerHTML = '<div class="empty-hint">Ricerca in corso…</div>';
    try {
      const res = await apiGet(`/api/search?q=${encodeURIComponent(q)}&filter=${encodeURIComponent(searchFilter)}`);
      renderSearchResults(res);
    } catch (err) {
      if (err.message !== "unauthorized") {
        box.innerHTML = '<div class="empty-hint">Errore durante la ricerca. Riprova.</div>';
      }
    }
  }

  function renderSearchResults(res) {
    const box = $("search-results");
    box.innerHTML = "";
    const tracks = res.tracks || [];
    const albums = res.albums || [];
    const playlists = res.playlists || [];

    if (!tracks.length && !albums.length && !playlists.length) {
      box.innerHTML = '<div class="empty-hint">Nessun risultato trovato.</div>';
      return;
    }

    if (tracks.length > 0) {
      const lbl = document.createElement("div");
      lbl.className = "section-label";
      lbl.textContent = "BRANI";
      box.appendChild(lbl);
      tracks.forEach((t) => box.appendChild(makeTrackRow(t)));
    }

    if (albums.length > 0) {
      const lbl = document.createElement("div");
      lbl.className = "section-label";
      lbl.textContent = "ALBUM";
      box.appendChild(lbl);
      const strip = document.createElement("div");
      strip.className = "card-strip";
      albums.forEach((a) => strip.appendChild(makeCollectionCard("album", a.id, a.title, a.artist, a.thumb)));
      box.appendChild(strip);
    }

    if (playlists.length > 0) {
      const lbl = document.createElement("div");
      lbl.className = "section-label";
      lbl.textContent = "PLAYLIST";
      box.appendChild(lbl);
      const strip = document.createElement("div");
      strip.className = "card-strip";
      playlists.forEach((p) => strip.appendChild(makeCollectionCard("playlist", p.id, p.title, p.author, p.thumb)));
      box.appendChild(strip);
    }
  }

  function makeTrackRow(t, onPlay) {
    const row = document.createElement("div");
    row.className = "track-row";
    const sub = artistText(t);
    row.innerHTML = `
      <img class="row-thumb" src="${escapeAttr(thumbUrl(t))}" alt="" loading="lazy" />
      <div class="row-info">
        <div class="row-title">${escapeHtml(t.title)}</div>
        <div class="row-sub">${escapeHtml(sub)}</div>
      </div>
      <div class="row-actions">
        <button class="row-act-btn" data-act="next" title="Riproduci successivo">
          <svg viewBox="0 0 24 24" class="ic">${ICONS.playNext}</svg>
        </button>
        <button class="row-act-btn" data-act="end" title="Aggiungi in coda">
          <svg viewBox="0 0 24 24" class="ic">${ICONS.plus}</svg>
        </button>
      </div>`;
    row.addEventListener("click", (e) => {
      const act = e.target.closest("[data-act]");
      if (act) {
        e.stopPropagation();
        const isNext = act.dataset.act === "next";
        sendCmd({ cmd: "enqueue_track", track: t, next: isNext });
        showToast(isNext ? "Riproduci successivo" : "Aggiunto in coda");
        return;
      }
      if (onPlay) {
        onPlay();
      } else {
        sendCmd({ cmd: "play_track", track: t });
        showToast(`In riproduzione: ${t.title}`);
      }
    });
    return row;
  }

  function makeCollectionCard(kind, id, title, sub, thumb) {
    const card = document.createElement("div");
    card.className = "media-card";
    card.innerHTML = `
      <img src="${escapeAttr(thumb || "/icon-192.png")}" alt="" loading="lazy" />
      <div class="card-title">${escapeHtml(title)}</div>
      <div class="card-sub">${escapeHtml(sub || "")}</div>`;
    card.addEventListener("click", () => openRemoteCollection(kind, id, title, sub));
    return card;
  }

  async function openRemoteCollection(kind, id, title, sub) {
    currentCollection = { kind, id };
    $("col-title").textContent = title;
    $("col-sub").textContent = sub || "";
    $("col-tracks").innerHTML = '<div class="empty-hint">Caricamento brani…</div>';
    $("collection-sheet").classList.remove("hidden");
    try {
      const data = kind === "local"
        ? await apiGet(`/api/local-playlist?id=${encodeURIComponent(id)}`)
        : await apiGet(`/api/collection?kind=${encodeURIComponent(kind)}&id=${encodeURIComponent(id)}`);
      const tracks = data.tracks || [];
      const container = $("col-tracks");
      container.innerHTML = "";
      if (!tracks.length) {
        container.innerHTML = '<div class="empty-hint">Nessun brano presente.</div>';
        return;
      }
      tracks.forEach((t, idx) => {
        container.appendChild(makeTrackRow(t, () => {
          if (kind === "local") {
            sendCmd({ cmd: "play_local_playlist", playlist_id: Number(id), index: idx, shuffle: false });
          } else {
            sendCmd({ cmd: "play_collection", kind, id, index: idx, shuffle: false });
          }
          $("collection-sheet").classList.add("hidden");
          showToast(`In riproduzione: ${t.title}`);
        }));
      });
    } catch (_) {
      $("col-tracks").innerHTML = '<div class="empty-hint">Impossibile caricare i brani.</div>';
    }
  }

  // ---- LIBRARY ----
  async function loadLibrary() {
    const body = $("library-body");
    body.innerHTML = '<div class="empty-hint">Caricamento libreria…</div>';
    try {
      libraryData = await apiGet("/api/library");
      renderLibrary();
    } catch (err) {
      if (err.message !== "unauthorized") {
        body.innerHTML = '<div class="empty-hint">Impossibile caricare la libreria.</div>';
      }
    }
  }

  function renderLibrary() {
    const body = $("library-body");
    if (!libraryData) return;
    body.innerHTML = "";
    if (activeLibSub === "liked") {
      const list = libraryData.liked || [];
      if (!list.length) {
        body.innerHTML = '<div class="empty-hint">Nessun brano nei Mi piace sul PC.</div>';
        return;
      }
      list.forEach((t, idx) => {
        body.appendChild(makeTrackRow(t, () => {
          sendCmd({ cmd: "play_liked", index: idx });
          showToast(`Mi piace: ${t.title}`);
        }));
      });
    } else if (activeLibSub === "recent") {
      const list = libraryData.recent || [];
      if (!list.length) {
        body.innerHTML = '<div class="empty-hint">Nessun ascolto recente sul PC.</div>';
        return;
      }
      list.forEach((t, idx) => {
        body.appendChild(makeTrackRow(t, () => {
          sendCmd({ cmd: "play_recent", index: idx });
          showToast(`Recenti: ${t.title}`);
        }));
      });
    } else {
      const pls = libraryData.playlists || [];
      if (!pls.length) {
        body.innerHTML = '<div class="empty-hint">Nessuna playlist locale creata sul PC.</div>';
        return;
      }
      pls.forEach((pl) => {
        const el = document.createElement("div");
        el.className = "pl-row";
        el.innerHTML = `
          <div>
            <div class="pl-name">${escapeHtml(pl.name)}</div>
            <div class="pl-count">${pl.track_count} brani</div>
          </div>
          <span style="color: var(--text-3)">›</span>`;
        el.addEventListener("click", () => openRemoteCollection("local", pl.id, pl.name, `${pl.track_count} brani`));
        body.appendChild(el);
      });
    }
  }

  function switchTab(tab) {
    activeTab = tab;
    document.querySelectorAll(".tab-btn").forEach((b) => b.classList.toggle("active", b.dataset.tab === tab));
    document.querySelectorAll(".view").forEach((v) => v.classList.toggle("active", v.id === `view-${tab}`));
    $("mini-bar").classList.toggle("hidden", tab === "player" || !state || !state.now_playing);
    if (tab === "library") loadLibrary();
    if (tab === "search") setTimeout(() => $("search-input").focus(), 80);
  }

  function escapeHtml(s) {
    return String(s || "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  }
  function escapeAttr(s) {
    return escapeHtml(s);
  }

  // ---- WIRE EVENTS ----
  $("btn-play").addEventListener("click", () => sendCmd({ cmd: "play_pause" }));
  $("mini-play").addEventListener("click", () => sendCmd({ cmd: "play_pause" }));
  $("btn-next").addEventListener("click", () => sendCmd({ cmd: "next" }));
  $("mini-next").addEventListener("click", () => sendCmd({ cmd: "next" }));
  $("btn-prev").addEventListener("click", () => sendCmd({ cmd: "previous" }));
  $("btn-shuffle").addEventListener("click", () => sendCmd({ cmd: "toggle_shuffle" }));
  $("btn-repeat").addEventListener("click", () => sendCmd({ cmd: "cycle_repeat" }));
  $("btn-like").addEventListener("click", () => sendCmd({ cmd: "toggle_like_current" }));
  $("btn-mute").addEventListener("click", () => sendCmd({ cmd: "toggle_mute" }));
  $("btn-clear-queue").addEventListener("click", () => sendCmd({ cmd: "clear_queue" }));
  $("mini-open-player").addEventListener("click", () => switchTab("player"));

  // Seek pointer drag
  const seekTrack = $("seek-track");
  function seekRatioFromEvent(ev) {
    const r = seekTrack.getBoundingClientRect();
    return Math.max(0, Math.min(1, (ev.clientX - r.left) / Math.max(1, r.width)));
  }
  seekTrack.addEventListener("pointerdown", (ev) => {
    if (!state || !state.dur_ms) return;
    draggingSeek = true;
    dragSeekRatio = seekRatioFromEvent(ev);
    seekTrack.classList.add("dragging");
    seekTrack.setPointerCapture(ev.pointerId);
  });
  seekTrack.addEventListener("pointermove", (ev) => {
    if (!draggingSeek) return;
    dragSeekRatio = seekRatioFromEvent(ev);
  });
  seekTrack.addEventListener("pointerup", (ev) => {
    if (!draggingSeek) return;
    dragSeekRatio = seekRatioFromEvent(ev);
    draggingSeek = false;
    seekTrack.classList.remove("dragging");
    if (state && state.dur_ms > 0) {
      sendCmd({ cmd: "seek_ms", ms: Math.round(dragSeekRatio * state.dur_ms) });
    }
  });
  seekTrack.addEventListener("pointercancel", () => {
    draggingSeek = false;
    seekTrack.classList.remove("dragging");
  });

  // Volume pointer drag
  const volTrack = $("vol-track");
  function applyVolFromEvent(ev, commit) {
    const r = volTrack.getBoundingClientRect();
    const v = Math.max(0, Math.min(1, (ev.clientX - r.left) / Math.max(1, r.width)));
    $("vol-fill").style.width = `${Math.round(v * 100)}%`;
    $("vol-pct").textContent = `${Math.round(v * 100)}%`;
    if (commit) sendCmd({ cmd: "set_volume", volume: Number(v.toFixed(2)) });
  }
  let lastVolSent = 0;
  volTrack.addEventListener("pointerdown", (ev) => {
    draggingVol = true;
    volTrack.setPointerCapture(ev.pointerId);
    applyVolFromEvent(ev, true);
  });
  volTrack.addEventListener("pointermove", (ev) => {
    if (!draggingVol) return;
    const now = performance.now();
    const shouldSend = now - lastVolSent > 70;
    if (shouldSend) lastVolSent = now;
    applyVolFromEvent(ev, shouldSend);
  });
  volTrack.addEventListener("pointerup", (ev) => {
    if (!draggingVol) return;
    draggingVol = false;
    applyVolFromEvent(ev, true);
  });
  volTrack.addEventListener("pointercancel", () => { draggingVol = false; });

  // Tabs
  document.querySelectorAll("#tab-bar .tab-btn").forEach((b) => {
    b.addEventListener("click", () => { haptic(); switchTab(b.dataset.tab); });
  });

  // Queue / Lyrics sub-tabs
  document.querySelectorAll("#queue-seg .seg-btn").forEach((b) => {
    b.addEventListener("click", () => {
      activeQueueSub = b.dataset.sub;
      document.querySelectorAll("#queue-seg .seg-btn").forEach((x) => x.classList.toggle("active", x === b));
      $("sub-queue").classList.toggle("hidden", activeQueueSub !== "queue");
      $("sub-lyrics").classList.toggle("hidden", activeQueueSub !== "lyrics");
    });
  });

  // Library sub-tabs
  document.querySelectorAll("#lib-seg .seg-btn").forEach((b) => {
    b.addEventListener("click", () => {
      activeLibSub = b.dataset.lib;
      document.querySelectorAll("#lib-seg .seg-btn").forEach((x) => x.classList.toggle("active", x === b));
      renderLibrary();
    });
  });

  // Search input & filter pills
  $("search-input").addEventListener("input", () => {
    const val = $("search-input").value;
    $("search-clear").classList.toggle("hidden", !val);
    clearTimeout(searchDebounce);
    searchDebounce = setTimeout(runSearch, 380);
  });
  $("search-input").addEventListener("keydown", (ev) => {
    if (ev.key === "Enter") {
      clearTimeout(searchDebounce);
      runSearch();
    }
  });
  $("search-clear").addEventListener("click", () => {
    $("search-input").value = "";
    $("search-clear").classList.add("hidden");
    runSearch();
  });
  document.querySelectorAll("#search-filters .pill").forEach((p) => {
    p.addEventListener("click", () => {
      searchFilter = p.dataset.filter;
      document.querySelectorAll("#search-filters .pill").forEach((x) => x.classList.toggle("active", x === p));
      if ($("search-input").value.trim()) runSearch();
    });
  });

  // Collection sheet controls
  $("col-close").addEventListener("click", () => $("collection-sheet").classList.add("hidden"));
  $("collection-sheet").addEventListener("click", (e) => {
    if (e.target === $("collection-sheet")) $("collection-sheet").classList.add("hidden");
  });
  $("col-play-all").addEventListener("click", () => {
    if (!currentCollection) return;
    if (currentCollection.kind === "local") {
      sendCmd({ cmd: "play_local_playlist", playlist_id: Number(currentCollection.id), index: 0, shuffle: false });
    } else {
      sendCmd({ cmd: "play_collection", kind: currentCollection.kind, id: currentCollection.id, index: 0, shuffle: false });
    }
    $("collection-sheet").classList.add("hidden");
  });
  $("col-shuffle-all").addEventListener("click", () => {
    if (!currentCollection) return;
    if (currentCollection.kind === "local") {
      sendCmd({ cmd: "play_local_playlist", playlist_id: Number(currentCollection.id), index: 0, shuffle: true });
    } else {
      sendCmd({ cmd: "play_collection", kind: currentCollection.kind, id: currentCollection.id, index: 0, shuffle: true });
    }
    $("collection-sheet").classList.add("hidden");
  });

  // Audio EQ & Sleep Timer sheet
  $("btn-audio-sheet").addEventListener("click", () => $("audio-sheet").classList.remove("hidden"));
  $("audio-close").addEventListener("click", () => $("audio-sheet").classList.add("hidden"));
  $("audio-sheet").addEventListener("click", (e) => {
    if (e.target === $("audio-sheet")) $("audio-sheet").classList.add("hidden");
  });
  document.querySelectorAll("#eq-pills .pill").forEach((p) => {
    p.addEventListener("click", () => sendCmd({ cmd: "set_eq_preset", preset: Number(p.dataset.eq) }));
  });
  document.querySelectorAll("#timer-pills .pill").forEach((p) => {
    p.addEventListener("click", () => sendCmd({ cmd: "set_sleep_timer", mode: Number(p.dataset.timer) }));
  });

  // Pairing submit
  $("auth-submit").addEventListener("click", () => {
    const val = $("auth-token-input").value.trim();
    if (!val) return;
    token = val;
    localStorage.setItem(TOKEN_KEY, token);
    hideAuth();
    connectWs();
  });

  // Reconnect immediately when phone wakes from sleep / switches back to tab
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible" && token && (!ws || ws.readyState !== WebSocket.OPEN)) {
      connectWs();
    }
  });

  // Initialize default icons & start loops
  $("icon-play").innerHTML = ICONS.play;
  $("mini-icon-play").innerHTML = ICONS.play;
  $("icon-like").innerHTML = ICONS.heart;
  $("icon-repeat").innerHTML = ICONS.repeat;
  $("icon-vol").innerHTML = ICONS.vol;

  connectWs();
  requestAnimationFrame(tickProgress);
})();
