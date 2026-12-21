(() => {
  const TOKEN_KEY = "musik_connect_token";
  const LANG_KEY = "musik_connect_lang";

  const I18N = {
    en: {
      noTrack: "No track",
      pickSomething: "Pick something to listen to",
      ariaLike: "Like",
      ariaProgress: "Progress",
      ariaShuffle: "Shuffle",
      ariaPrev: "Previous",
      ariaPlayPause: "Play or Pause",
      ariaNext: "Next",
      ariaRepeat: "Repeat",
      ariaMute: "Mute",
      ariaVolume: "Volume",
      ariaClear: "Clear",
      ariaClose: "Close",
      ariaRemove: "Remove",
      searchTitle: "Search YouTube Music",
      searchPlaceholder: "Songs, albums, artists, playlists…",
      filterAll: "All",
      filterSongs: "Songs",
      filterAlbums: "Albums",
      filterPlaylists: "Playlists",
      searchEmptyHint: "Search for a song or album to play it right away on your PC.",
      searching: "Searching…",
      searchError: "Search failed. Please try again.",
      noResults: "No results found.",
      secTracks: "SONGS",
      secAlbums: "ALBUMS",
      secPlaylists: "PLAYLISTS",
      tabQueue: "Queue",
      tabLyrics: "Lyrics",
      upNext: "UP NEXT",
      clear: "Clear",
      libraryTitle: "PC Library",
      libLiked: "Liked",
      libRecent: "Recent",
      libPlaylists: "Playlists",
      loadingLibrary: "Loading library…",
      libraryError: "Could not load library.",
      emptyLiked: "No liked tracks on your PC yet.",
      emptyRecent: "No recent listening history on your PC.",
      emptyPlaylists: "No local playlists on your PC yet.",
      navPlayer: "Player",
      navSearch: "Search",
      navQueue: "Queue",
      navLibrary: "Library",
      collection: "Collection",
      playAll: "Play all",
      shuffle: "Shuffle",
      pcEqualizer: "PC EQUALIZER",
      eqNight: "Night",
      eqTreble: "Treble",
      endOfTrack: "End of track",
      languageLabel: "LANGUAGE",
      langAuto: "Auto",
      pairTitle: "Pair Musik Connect",
      pairDesc: "Scan the QR code in Musik Settings on your PC or enter the pairing token below.",
      pairPlaceholder: "Pairing token…",
      pairSubmit: "Connect to PC",
      pcUnreachable: "PC unreachable",
      tokenInvalid: "Expired or invalid token. Scan the QR code again in Musik PC.",
      tokenRevoked: "The pairing code was rotated on your PC. Scan the new QR code in Settings.",
      tokenInvalidScan: "Invalid token. Scan the QR code in Musik PC Settings.",
      notPaired: "Not paired",
      connecting: "Connecting…",
      pairRevoked: "Pairing revoked",
      reconnecting: "Reconnecting…",
      loading: "Loading…",
      buffering: "Buffering…",
      muted: "Muted",
      queueEmpty: "Playback queue is empty.",
      syncedLyrics: "Synced lyrics",
      plainLyrics: "Plain lyrics",
      tapToSeek: "Tap a line to seek",
      noLyrics: "No lyrics available for this track.",
      playNext: "Play next",
      addToQueue: "Add to queue",
      addedToQueue: "Added to queue",
      nowPlayingToast: "Playing: ",
      likedToast: "Liked: ",
      recentToast: "Recent: ",
      loadingTracks: "Loading tracks…",
      noTracks: "No tracks found.",
      loadTracksError: "Could not load tracks.",
      tracksCount: (n) => `${n} ${n === 1 ? "track" : "tracks"}`,
    },
    it: {
      noTrack: "Nessun brano",
      pickSomething: "Scegli qualcosa da ascoltare",
      ariaLike: "Mi piace",
      ariaProgress: "Progresso",
      ariaShuffle: "Casuale",
      ariaPrev: "Precedente",
      ariaPlayPause: "Riproduci o Pausa",
      ariaNext: "Successivo",
      ariaRepeat: "Ripeti",
      ariaMute: "Muto",
      ariaVolume: "Volume",
      ariaClear: "Pulisci",
      ariaClose: "Chiudi",
      ariaRemove: "Rimuovi",
      searchTitle: "Cerca su YouTube Music",
      searchPlaceholder: "Brani, album, artisti, playlist…",
      filterAll: "Tutto",
      filterSongs: "Brani",
      filterAlbums: "Album",
      filterPlaylists: "Playlist",
      searchEmptyHint: "Cerca un brano o un album per riprodurlo subito sul PC.",
      searching: "Ricerca in corso…",
      searchError: "Errore durante la ricerca. Riprova.",
      noResults: "Nessun risultato trovato.",
      secTracks: "BRANI",
      secAlbums: "ALBUM",
      secPlaylists: "PLAYLIST",
      tabQueue: "Coda",
      tabLyrics: "Testi",
      upNext: "PROSSIMI BRANI",
      clear: "Svuota",
      libraryTitle: "Libreria del PC",
      libLiked: "Mi piace",
      libRecent: "Recenti",
      libPlaylists: "Playlist",
      loadingLibrary: "Caricamento libreria…",
      libraryError: "Impossibile caricare la libreria.",
      emptyLiked: "Nessun brano nei Mi piace sul PC.",
      emptyRecent: "Nessun ascolto recente sul PC.",
      emptyPlaylists: "Nessuna playlist locale creata sul PC.",
      navPlayer: "Player",
      navSearch: "Cerca",
      navQueue: "Coda",
      navLibrary: "Libreria",
      collection: "Raccolta",
      playAll: "Riproduci tutto",
      shuffle: "Casuale",
      pcEqualizer: "EQUALIZZATORE PC",
      eqNight: "Notte",
      eqTreble: "Alti",
      endOfTrack: "Fine brano",
      languageLabel: "LINGUA",
      langAuto: "Auto",
      pairTitle: "Abbina Musik Connect",
      pairDesc: "Scansiona il QR code nelle Impostazioni di Musik sul PC oppure inserisci il codice token qui sotto.",
      pairPlaceholder: "Token di abbinamento…",
      pairSubmit: "Connetti al PC",
      pcUnreachable: "PC non raggiungibile",
      tokenInvalid: "Token scaduto o non valido. Scansiona di nuovo il QR code su Musik PC.",
      tokenRevoked: "Il codice è stato rigenerato sul PC. Scansiona il nuovo QR code nelle Impostazioni.",
      tokenInvalidScan: "Token non valido. Scansiona il QR code nelle Impostazioni di Musik PC.",
      notPaired: "Non abbinato",
      connecting: "Connessione…",
      pairRevoked: "Abbinamento revocato",
      reconnecting: "Riconnessione…",
      loading: "Caricamento…",
      buffering: "Buffering…",
      muted: "Muto",
      queueEmpty: "La coda di riproduzione è vuota.",
      syncedLyrics: "Testo sincronizzato",
      plainLyrics: "Testo non sincronizzato",
      tapToSeek: "Tocca una riga per saltare",
      noLyrics: "Nessun testo disponibile per questo brano.",
      playNext: "Riproduci successivo",
      addToQueue: "Aggiungi in coda",
      addedToQueue: "Aggiunto in coda",
      nowPlayingToast: "In riproduzione: ",
      likedToast: "Mi piace: ",
      recentToast: "Recenti: ",
      loadingTracks: "Caricamento brani…",
      noTracks: "Nessun brano presente.",
      loadTracksError: "Impossibile caricare i brani.",
      tracksCount: (n) => `${n} brani`,
    },
  };

  function resolveLang(pref) {
    if (pref === "it" || pref === "en") return pref;
    const nav = (navigator.language || "en").toLowerCase();
    return nav.startsWith("it") ? "it" : "en";
  }

  let langPref = localStorage.getItem(LANG_KEY) || "auto";
  let lang = resolveLang(langPref);

  function t(key) {
    return (I18N[lang] && I18N[lang][key] !== undefined) ? I18N[lang][key] : I18N.en[key];
  }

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

  function applyStaticTranslations() {
    document.documentElement.lang = lang;
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      el.textContent = t(el.dataset.i18n);
    });
    document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => {
      el.placeholder = t(el.dataset.i18nPlaceholder);
    });
    document.querySelectorAll("[data-i18n-aria]").forEach((el) => {
      el.setAttribute("aria-label", t(el.dataset.i18nAria));
    });
    document.querySelectorAll("#lang-pills .pill").forEach((b) => {
      b.classList.toggle("active", b.dataset.lang === langPref);
    });
    lastLyricsKey = "";
    if (state) renderState();
    if (libraryData) renderLibrary();
  }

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
    }).catch(() => showToast(t("pcUnreachable")));
  }

  async function apiGet(path) {
    const sep = path.includes("?") ? "&" : "?";
    const resp = await fetch(`${path}${sep}token=${encodeURIComponent(token)}`);
    if (resp.status === 401) {
      showAuth(t("tokenInvalid"));
      throw new Error("unauthorized");
    }
    if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
    return resp.json();
  }

  function connectWs() {
    clearTimeout(reconnectTimer);
    if (!token) {
      setStatus("offline", t("notPaired"));
      showAuth();
      return;
    }
    if (ws) {
      try { ws.close(); } catch (_) {}
      ws = null;
    }
    setStatus("connecting", state ? state.device_name : t("connecting"));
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
          setStatus("offline", t("pairRevoked"));
          showAuth(t("tokenRevoked"));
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
      setStatus("offline", t("reconnecting"));
      reconnectTimer = setTimeout(connectWs, reconnectDelay);
      reconnectDelay = Math.min(5000, Math.round(reconnectDelay * 1.5));
    };

    sock.onerror = () => {
      fetch(`/api/state?token=${encodeURIComponent(token)}`).then((r) => {
        if (r.status === 401) {
          localStorage.removeItem(TOKEN_KEY);
          token = "";
          showAuth(t("tokenInvalidScan"));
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

    if (Array.isArray(state.accent) && state.accent.length === 3) {
      document.documentElement.style.setProperty("--accent-r", state.accent[0]);
      document.documentElement.style.setProperty("--accent-g", state.accent[1]);
      document.documentElement.style.setProperty("--accent-b", state.accent[2]);
    }

    const np = state.now_playing;
    const isPlaying = state.play_state === "playing";
    const playIntent = state.play_when_ready || isPlaying;

    $("np-title").textContent = np ? np.title : t("noTrack");
    $("np-artist").textContent =
      state.play_state === "loading" ? t("loading") :
      state.play_state === "buffering" ? t("buffering") :
      np ? np.artist : t("pickSomething");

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

    $("mini-title").textContent = np ? np.title : t("noTrack");
    $("mini-artist").textContent = np ? np.artist : "";
    $("mini-cover").src = np && np.thumb_url ? np.thumb_url : "/icon-192.png";
    $("mini-bar").classList.toggle("hidden", activeTab === "player" || !np);

    const playIcon = playIntent ? ICONS.pause : ICONS.play;
    $("icon-play").innerHTML = playIcon;
    $("mini-icon-play").innerHTML = playIcon;

    $("icon-like").innerHTML = state.liked ? ICONS.heartFilled : ICONS.heart;
    $("btn-like").classList.toggle("active", !!state.liked);

    $("btn-shuffle").classList.toggle("active", !!state.shuffle);
    $("btn-repeat").classList.toggle("active", state.repeat !== "off");
    $("icon-repeat").innerHTML = state.repeat === "one" ? ICONS.repeatOne : ICONS.repeat;

    $("codec-badge").textContent = state.codec_badge || "";
    const audioActive = state.sleep_timer_active || (state.eq_preset && state.eq_preset !== 0);
    $("btn-audio-sheet").classList.toggle("active", !!audioActive);
    $("audio-pill-label").textContent = state.sleep_timer_active && state.sleep_timer_label
      ? state.sleep_timer_label
      : "Audio";
    $("sheet-timer-label").textContent = state.sleep_timer_active ? state.sleep_timer_label : "";

    document.querySelectorAll("#eq-pills .pill").forEach((b) => {
      b.classList.toggle("active", Number(b.dataset.eq) === state.eq_preset);
    });
    document.querySelectorAll("#timer-pills .pill").forEach((b) => {
      b.classList.toggle("active", Number(b.dataset.timer) === state.sleep_timer_mode);
    });

    if (!draggingVol) {
      const vol = state.muted ? 0 : Math.max(0, Math.min(1, state.volume || 0));
      $("vol-fill").style.width = `${Math.round(vol * 100)}%`;
      $("vol-pct").textContent = state.muted ? t("muted") : `${Math.round(vol * 100)}%`;
    }
    $("icon-vol").innerHTML = (state.muted || state.volume <= 0.01) ? ICONS.volMute : ICONS.vol;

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
      list.innerHTML = `<div class="empty-hint">${escapeHtml(t("queueEmpty"))}</div>`;
      return;
    }
    list.innerHTML = "";
    items.forEach((tItem, idx) => {
      const row = document.createElement("div");
      row.className = "track-row" + (state.queue_index === idx ? " playing" : "");
      row.innerHTML = `
        <img class="row-thumb" src="${escapeAttr(thumbUrl(tItem))}" alt="" loading="lazy" />
        <div class="row-info">
          <div class="row-title">${escapeHtml(tItem.title)}</div>
          <div class="row-sub">${escapeHtml(tItem.artist)}</div>
        </div>
        <div class="row-actions">
          <button class="row-act-btn" data-rm="${idx}" aria-label="${escapeAttr(t("ariaRemove"))}">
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
    const key = `${state.now_playing ? state.now_playing.id : ""}:${state.lyrics_kind}:${(state.lyrics_lines || []).length}:${(state.lyrics_plain || "").length}:${lang}`;
    const body = $("lyrics-body");
    const meta = $("lyrics-meta");

    if (key !== lastLyricsKey) {
      lastLyricsKey = key;
      lastActiveLyric = -1;
      if (state.lyrics_kind === "synced" && state.lyrics_lines && state.lyrics_lines.length > 0) {
        meta.textContent = `${t("syncedLyrics")}${state.lyrics_provider ? " · " + state.lyrics_provider : ""} · ${t("tapToSeek")}`;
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
        meta.textContent = `${t("plainLyrics")}${state.lyrics_provider ? " · " + state.lyrics_provider : ""}`;
        body.innerHTML = `<div class="lyrics-plain">${escapeHtml(state.lyrics_plain)}</div>`;
      } else {
        meta.textContent = "";
        body.innerHTML = `<div class="empty-hint">${escapeHtml(t("noLyrics"))}</div>`;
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
      box.innerHTML = `<div class="empty-hint">${escapeHtml(t("searchEmptyHint"))}</div>`;
      return;
    }
    box.innerHTML = `<div class="empty-hint">${escapeHtml(t("searching"))}</div>`;
    try {
      const res = await apiGet(`/api/search?q=${encodeURIComponent(q)}&filter=${encodeURIComponent(searchFilter)}`);
      renderSearchResults(res);
    } catch (err) {
      if (err.message !== "unauthorized") {
        box.innerHTML = `<div class="empty-hint">${escapeHtml(t("searchError"))}</div>`;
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
      box.innerHTML = `<div class="empty-hint">${escapeHtml(t("noResults"))}</div>`;
      return;
    }

    if (tracks.length > 0) {
      const lbl = document.createElement("div");
      lbl.className = "section-label";
      lbl.textContent = t("secTracks");
      box.appendChild(lbl);
      tracks.forEach((tr) => box.appendChild(makeTrackRow(tr)));
    }

    if (albums.length > 0) {
      const lbl = document.createElement("div");
      lbl.className = "section-label";
      lbl.textContent = t("secAlbums");
      box.appendChild(lbl);
      const strip = document.createElement("div");
      strip.className = "card-strip";
      albums.forEach((a) => strip.appendChild(makeCollectionCard("album", a.id, a.title, a.artist, a.thumb)));
      box.appendChild(strip);
    }

    if (playlists.length > 0) {
      const lbl = document.createElement("div");
      lbl.className = "section-label";
      lbl.textContent = t("secPlaylists");
      box.appendChild(lbl);
      const strip = document.createElement("div");
      strip.className = "card-strip";
      playlists.forEach((p) => strip.appendChild(makeCollectionCard("playlist", p.id, p.title, p.author, p.thumb)));
      box.appendChild(strip);
    }
  }

  function makeTrackRow(tr, onPlay) {
    const row = document.createElement("div");
    row.className = "track-row";
    const sub = artistText(tr);
    row.innerHTML = `
      <img class="row-thumb" src="${escapeAttr(thumbUrl(tr))}" alt="" loading="lazy" />
      <div class="row-info">
        <div class="row-title">${escapeHtml(tr.title)}</div>
        <div class="row-sub">${escapeHtml(sub)}</div>
      </div>
      <div class="row-actions">
        <button class="row-act-btn" data-act="next" title="${escapeAttr(t("playNext"))}">
          <svg viewBox="0 0 24 24" class="ic">${ICONS.playNext}</svg>
        </button>
        <button class="row-act-btn" data-act="end" title="${escapeAttr(t("addToQueue"))}">
          <svg viewBox="0 0 24 24" class="ic">${ICONS.plus}</svg>
        </button>
      </div>`;
    row.addEventListener("click", (e) => {
      const act = e.target.closest("[data-act]");
      if (act) {
        e.stopPropagation();
        const isNext = act.dataset.act === "next";
        sendCmd({ cmd: "enqueue_track", track: tr, next: isNext });
        showToast(isNext ? t("playNext") : t("addedToQueue"));
        return;
      }
      if (onPlay) {
        onPlay();
      } else {
        sendCmd({ cmd: "play_track", track: tr });
        showToast(`${t("nowPlayingToast")}${tr.title}`);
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
    $("col-tracks").innerHTML = `<div class="empty-hint">${escapeHtml(t("loadingTracks"))}</div>`;
    $("collection-sheet").classList.remove("hidden");
    try {
      const data = kind === "local"
        ? await apiGet(`/api/local-playlist?id=${encodeURIComponent(id)}`)
        : await apiGet(`/api/collection?kind=${encodeURIComponent(kind)}&id=${encodeURIComponent(id)}`);
      const tracks = data.tracks || [];
      const container = $("col-tracks");
      container.innerHTML = "";
      if (!tracks.length) {
        container.innerHTML = `<div class="empty-hint">${escapeHtml(t("noTracks"))}</div>`;
        return;
      }
      tracks.forEach((tr, idx) => {
        container.appendChild(makeTrackRow(tr, () => {
          if (kind === "local") {
            sendCmd({ cmd: "play_local_playlist", playlist_id: Number(id), index: idx, shuffle: false });
          } else {
            sendCmd({ cmd: "play_collection", kind, id, index: idx, shuffle: false });
          }
          $("collection-sheet").classList.add("hidden");
          showToast(`${t("nowPlayingToast")}${tr.title}`);
        }));
      });
    } catch (_) {
      $("col-tracks").innerHTML = `<div class="empty-hint">${escapeHtml(t("loadTracksError"))}</div>`;
    }
  }

  // ---- LIBRARY ----
  async function loadLibrary() {
    const body = $("library-body");
    body.innerHTML = `<div class="empty-hint">${escapeHtml(t("loadingLibrary"))}</div>`;
    try {
      libraryData = await apiGet("/api/library");
      renderLibrary();
    } catch (err) {
      if (err.message !== "unauthorized") {
        body.innerHTML = `<div class="empty-hint">${escapeHtml(t("libraryError"))}</div>`;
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
        body.innerHTML = `<div class="empty-hint">${escapeHtml(t("emptyLiked"))}</div>`;
        return;
      }
      list.forEach((tr, idx) => {
        body.appendChild(makeTrackRow(tr, () => {
          sendCmd({ cmd: "play_liked", index: idx });
          showToast(`${t("likedToast")}${tr.title}`);
        }));
      });
    } else if (activeLibSub === "recent") {
      const list = libraryData.recent || [];
      if (!list.length) {
        body.innerHTML = `<div class="empty-hint">${escapeHtml(t("emptyRecent"))}</div>`;
        return;
      }
      list.forEach((tr, idx) => {
        body.appendChild(makeTrackRow(tr, () => {
          sendCmd({ cmd: "play_recent", index: idx });
          showToast(`${t("recentToast")}${tr.title}`);
        }));
      });
    } else {
      const pls = libraryData.playlists || [];
      if (!pls.length) {
        body.innerHTML = `<div class="empty-hint">${escapeHtml(t("emptyPlaylists"))}</div>`;
        return;
      }
      pls.forEach((pl) => {
        const countText = t("tracksCount")(pl.track_count);
        const el = document.createElement("div");
        el.className = "pl-row";
        el.innerHTML = `
          <div>
            <div class="pl-name">${escapeHtml(pl.name)}</div>
            <div class="pl-count">${escapeHtml(countText)}</div>
          </div>
          <span style="color: var(--text-3)">›</span>`;
        el.addEventListener("click", () => openRemoteCollection("local", pl.id, pl.name, countText));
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

  document.querySelectorAll("#tab-bar .tab-btn").forEach((b) => {
    b.addEventListener("click", () => { haptic(); switchTab(b.dataset.tab); });
  });

  document.querySelectorAll("#queue-seg .seg-btn").forEach((b) => {
    b.addEventListener("click", () => {
      activeQueueSub = b.dataset.sub;
      document.querySelectorAll("#queue-seg .seg-btn").forEach((x) => x.classList.toggle("active", x === b));
      $("sub-queue").classList.toggle("hidden", activeQueueSub !== "queue");
      $("sub-lyrics").classList.toggle("hidden", activeQueueSub !== "lyrics");
    });
  });

  document.querySelectorAll("#lib-seg .seg-btn").forEach((b) => {
    b.addEventListener("click", () => {
      activeLibSub = b.dataset.lib;
      document.querySelectorAll("#lib-seg .seg-btn").forEach((x) => x.classList.toggle("active", x === b));
      renderLibrary();
    });
  });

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
  document.querySelectorAll("#lang-pills .pill").forEach((p) => {
    p.addEventListener("click", () => {
      langPref = p.dataset.lang;
      localStorage.setItem(LANG_KEY, langPref);
      lang = resolveLang(langPref);
      applyStaticTranslations();
    });
  });

  $("auth-submit").addEventListener("click", () => {
    const val = $("auth-token-input").value.trim();
    if (!val) return;
    token = val;
    localStorage.setItem(TOKEN_KEY, token);
    hideAuth();
    connectWs();
  });

  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible" && token && (!ws || ws.readyState !== WebSocket.OPEN)) {
      connectWs();
    }
  });

  $("icon-play").innerHTML = ICONS.play;
  $("mini-icon-play").innerHTML = ICONS.play;
  $("icon-like").innerHTML = ICONS.heart;
  $("icon-repeat").innerHTML = ICONS.repeat;
  $("icon-vol").innerHTML = ICONS.vol;

  applyStaticTranslations();
  connectWs();
  requestAnimationFrame(tickProgress);
})();
