(() => {
  'use strict';

  const STORAGE_KEY = 'homescreen_layout_v1';
  const PICKUP_HOLD_MS = 300;
  const EMPTY_HOLD_MS = 500;
  const MOVE_CANCEL_PX = 8;
  const REF_PAGE_W = 360;
  const REF_PAGE_H = 602;

  const FALLBACK_CONFIG = {
    device: {
      wallpaper: 'resources/wallpaper.png',
      statusBar: {
        usbConnected: true,
        usbDebugging: true,
        signalStrength: 3,
        batteryLevel: 82,
        charging: true,
        timeFormat: '24h',
      },
    },
    grid: {
      columns: 4,
      rows: 4,
      pages: 5,
      defaultPage: 2,
    },
    dock: [
      { id: 'phone', name: 'Phone', icon: 'icons/Phone.png', action: 'app' },
      { id: 'people', name: 'People', icon: 'icons/People.png', action: 'app' },
      { id: 'drawer', name: 'All Apps', icon: 'icon.png', action: 'drawer' },
      { id: 'messaging', name: 'Messaging', icon: 'icons/Messaging.png', action: 'app' },
      { id: 'browser', name: 'Browser', icon: 'icons/Browser.png', action: 'app' },
    ],
    homeItems: [
      {
        id: 'google-search-widget',
        type: 'widget',
        name: 'Google Search',
        widgetType: 'google-search',
        src: 'widgets/google-search.html',
        interactive: true,
        page: 2,
        col: 0,
        row: 0,
        colSpan: 4,
        rowSpan: 1,
      },
      {
        id: 'analog-clock-widget',
        type: 'widget',
        name: 'Analog clock',
        widgetType: 'analog-clock',
        src: 'widgets/analog-clock.html',
        page: 2,
        col: 1,
        row: 1,
        colSpan: 2,
        rowSpan: 2,
      },
      {
        id: 'camera-shortcut',
        type: 'app',
        name: 'Camera',
        icon: 'icons/Camera.png',
        page: 2,
        col: 0,
        row: 3,
      },
    ],
    drawerWidgets: [
      {
        id: 'google-search',
        name: 'Google Search',
        src: 'widgets/google-search.html',
        colSpan: 4,
        rowSpan: 1,
        interactive: true,
      },
      {
        id: 'analog-clock',
        name: 'Analog clock',
        src: 'widgets/analog-clock.html',
        colSpan: 2,
        rowSpan: 2,
        interactive: false,
      },
      {
        id: 'picture-frame',
        name: 'Picture frame',
        src: 'widgets/picture-frame.html',
        colSpan: 2,
        rowSpan: 2,
        interactive: false,
      },
      {
        id: 'feed',
        name: 'News feed',
        src: 'widgets/feed.html',
        colSpan: 2,
        rowSpan: 3,
        interactive: false,
      },
    ],
    drawerApps: [
      { id: 'books', name: 'Books', icon: 'icons/Books.png' },
      { id: 'browser', name: 'Browser', icon: 'icons/Browser.png' },
      { id: 'calculator', name: 'Calculator', icon: 'icons/Calculator.png' },
      { id: 'calendar', name: 'Calendar', icon: 'icons/Calendar.png' },
      { id: 'camera', name: 'Camera', icon: 'icons/Camera.png' },
      { id: 'clock', name: 'Clock', icon: 'icons/Clock.png' },
      { id: 'downloads', name: 'Downloads', icon: 'icons/Downloads.png' },
      { id: 'earth', name: 'Earth', icon: 'icons/Earth.png' },
      { id: 'email', name: 'Email', icon: 'icons/Email.png' },
      { id: 'gallery', name: 'Gallery', icon: 'icons/Gallery.png' },
      { id: 'gmail', name: 'Gmail', icon: 'icons/Gmail.png' },
      { id: 'google-plus', name: 'Google+', icon: 'icons/Google+.png' },
      { id: 'latitude', name: 'Latitude', icon: 'icons/Latitude.png' },
      { id: 'maps', name: 'Maps', icon: 'icons/Maps.png' },
      { id: 'market', name: 'Market', icon: 'icons/Market.png' },
      { id: 'messaging', name: 'Messaging', icon: 'icons/Messaging.png' },
      { id: 'messenger', name: 'Messenger', icon: 'icons/Messenger.png' },
      { id: 'movie-studio', name: 'Movie Studio', icon: 'icons/Movie Studio.png' },
      { id: 'music', name: 'Music', icon: 'icons/Music.png' },
      { id: 'music-player', name: 'Music Player', icon: 'icons/Music Player.png' },
      { id: 'navigation', name: 'Navigation', icon: 'icons/Navigation.png' },
      { id: 'news-weather', name: 'News & Weather', icon: 'icons/News & Weather.png' },
      { id: 'people', name: 'People', icon: 'icons/People.png' },
      { id: 'phone', name: 'Phone', icon: 'icons/Phone.png' },
      { id: 'places', name: 'Places', icon: 'icons/Places.png' },
      { id: 'settings', name: 'Settings', icon: 'icons/Settings.png' },
      { id: 'sound-recorder', name: 'Sound Recorder', icon: 'icons/Sound Recorder.png' },
      { id: 'talk', name: 'Talk', icon: 'icons/Talk.png' },
      { id: 'youtube', name: 'YouTube', icon: 'icons/YouTube.png' },
    ],
  };

  const state = {
    defaultConfig: null,
    config: null,
    currentPage: 2,
    drawerOpen: false,
    homeMenuOpen: false,
    drawerTab: 'apps',
    drawerPage: 0,
    drawerAppsPageCount: 1,
    drawerTotalPages: 2,
    indicatorTimer: null,
    homeOutlineTimer: null,
    drawerOutlineTimer: null,
    toastTimer: null,
    activeDrag: null,
    focusedWidgetEl: null,
    cancelWorkspaceSwipe: null,
    suppressDrawerClick: false,
    layout: {
      uiScale: 1,
      pageW: REF_PAGE_W,
      pageGap: 0,
      isMultiPage: false,
    },
  };

  const els = {
    screen: document.getElementById('android-screen'),
    wallpaperLayer: document.getElementById('wallpaper-layer'),
    statusTime: document.getElementById('status-time'),
    removeBar: document.getElementById('remove-bar'),
    edgeGlowLeft: document.getElementById('edge-glow-left'),
    edgeGlowRight: document.getElementById('edge-glow-right'),
    workspaceViewport: document.getElementById('workspace-viewport'),
    workspaceTrack: document.getElementById('workspace-track'),
    pageIndicatorGlow: document.getElementById('page-indicator-glow'),
    dock: document.getElementById('dock'),
    appDrawer: document.getElementById('app-drawer'),
    drawerTabs: document.querySelectorAll('.drawer-tab'),
    drawerTabIndicator: document.getElementById('drawer-tab-indicator'),
    drawerAppsPanel: document.getElementById('drawer-apps-panel'),
    drawerPagesTrack: document.getElementById('drawer-pages-track'),
    drawerPageIndicator: document.getElementById('drawer-page-indicator'),
    drawerCloseBtn: document.getElementById('drawer-close-btn'),
    homeOptionsOverlay: document.getElementById('home-options-overlay'),
    homeOptionsDialog: document.getElementById('home-options-dialog'),
    homeOptionsCancel: document.getElementById('home-options-cancel'),
    menuTimeBadge: document.getElementById('menu-time-badge'),
    toast: document.getElementById('holo-toast'),
  };

  /* -------------------------------------------------------------
     JSON Loader + localStorage Persistence
  ------------------------------------------------------------- */
  async function fetchJson(url) {
    const response = await fetch(url, { cache: 'no-store' });
    if (!response.ok) {
      throw new Error(`HTTP ${response.status} loading ${url}`);
    }
    return response.json();
  }

  async function loadBaseConfig() {
    const [layoutResult, appsResult, widgetsResult] = await Promise.allSettled([
      fetchJson('./default-layout.json'),
      fetchJson('system-data://1/packages/available.json'), // fetchJson('./drawer-apps.json'),
      fetchJson('./drawer-widgets.json'),
    ]);

    const baseLayout =
      layoutResult.status === 'fulfilled' && layoutResult.value
        ? layoutResult.value
        : (() => {
            console.warn(
              'Could not fetch default-layout.json, using fallback layout:',
              layoutResult.reason
            );
            return structuredClone(FALLBACK_CONFIG);
          })();

    const drawerAppsRaw =
      appsResult.status === 'fulfilled' && appsResult.value
        ? appsResult.value
        : (() => {
            console.warn(
              'Could not fetch drawer-apps.json, using fallback drawer apps:',
              appsResult.reason
            );
            return structuredClone(FALLBACK_CONFIG.drawerApps);
          })();

    const drawerWidgetsRaw =
      widgetsResult.status === 'fulfilled' && widgetsResult.value
        ? widgetsResult.value
        : (() => {
            console.warn(
              'Could not fetch drawer-widgets.json, using fallback widgets:',
              widgetsResult.reason
            );
            return structuredClone(FALLBACK_CONFIG.drawerWidgets);
          })();

    const drawerApps = Array.isArray(drawerAppsRaw)
      ? drawerAppsRaw
      : drawerAppsRaw.drawerApps || drawerAppsRaw.apps || [];

    const drawerWidgets = Array.isArray(drawerWidgetsRaw)
      ? drawerWidgetsRaw
      : drawerWidgetsRaw.drawerWidgets || drawerWidgetsRaw.widgets || [];

    return {
      ...baseLayout,
      drawerApps,
      drawerWidgets,
    };
  }

  function resolveWidgetMeta(item, widgetCatalog) {
    const catalog = widgetCatalog || state.config?.drawerWidgets || FALLBACK_CONFIG.drawerWidgets;
    const match = catalog.find(
      (w) =>
        (item.src && w.src === item.src) ||
        (item.widgetType && w.id === item.widgetType) ||
        w.id === item.id
    );
    return {
      name: item.name || match?.name || 'Widget',
      src: item.src || match?.src || (item.widgetType ? `widgets/${item.widgetType}.html` : ''),
      interactive: Boolean(item.interactive ?? match?.interactive ?? false),
    };
  }

  function loadSavedLayout(baseConfig) {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      if (!raw) return null;
      const saved = JSON.parse(raw);
      if (!saved || !Array.isArray(saved.homeItems)) return null;

      const { columns, rows, pages } = baseConfig.grid;
      const validItems = saved.homeItems
        .filter((item) => {
          if (!item || typeof item.id !== 'string') return false;
          if (item.type !== 'app' && item.type !== 'widget') return false;
          const cs = Number(item.colSpan) || 1;
          const rs = Number(item.rowSpan) || 1;
          const p = Number(item.page);
          const c = Number(item.col);
          const r = Number(item.row);
          return (
            Number.isInteger(p) &&
            p >= 0 &&
            p < pages &&
            Number.isInteger(c) &&
            c >= 0 &&
            c + cs <= columns &&
            Number.isInteger(r) &&
            r >= 0 &&
            r + rs <= rows
          );
        })
        .map((item) => {
          if (item.type !== 'widget') return item;
          const meta = resolveWidgetMeta(item, baseConfig.drawerWidgets);
          return {
            ...item,
            name: meta.name,
            src: meta.src,
            interactive: meta.interactive,
          };
        });

      let validDock = structuredClone(baseConfig.dock);
      if (Array.isArray(saved.dock) && saved.dock.length === baseConfig.dock.length) {
        const sanitized = saved.dock.map((slot, idx) => {
          if (baseConfig.dock[idx]?.action === 'drawer') {
            return structuredClone(baseConfig.dock[idx]);
          }
          if (slot === null) return null;
          if (
            slot &&
            typeof slot === 'object' &&
            typeof slot.name === 'string' &&
            typeof slot.icon === 'string'
          ) {
            return {
              id: typeof slot.id === 'string' ? slot.id : `dock-${idx}`,
              name: slot.name,
              icon: slot.icon,
              action: 'app',
            };
          }
          return null;
        });
        validDock = sanitized;
      }

      const savedPage =
        Number.isInteger(saved.currentPage) && saved.currentPage >= 0 && saved.currentPage < pages
          ? saved.currentPage
          : baseConfig.grid.defaultPage;

      const savedTimeFormat =
        saved.timeFormat === '12h' || saved.timeFormat === '24h'
          ? saved.timeFormat
          : baseConfig.device?.statusBar?.timeFormat || '24h';

      return {
        homeItems: validItems,
        dock: validDock,
        currentPage: savedPage,
        timeFormat: savedTimeFormat,
      };
    } catch (err) {
      console.warn('Ignoring corrupted saved layout in localStorage:', err);
      return null;
    }
  }

  function saveLayout() {
    try {
      const payload = {
        version: 1,
        homeItems: state.config.homeItems,
        dock: state.config.dock,
        currentPage: state.currentPage,
        timeFormat: state.config.device?.statusBar?.timeFormat || '24h',
      };
      localStorage.setItem(STORAGE_KEY, JSON.stringify(payload));
    } catch (err) {
      console.warn('Failed to save layout to localStorage:', err);
    }
  }

  function resetLayoutToDefault() {
    try {
      localStorage.removeItem(STORAGE_KEY);
    } catch (_) {
      // Ignore storage removal errors
    }
    blurFocusedWidget();
    state.config = structuredClone(state.defaultConfig);
    state.currentPage = state.config.grid?.defaultPage ?? 2;
    applyWallpaper();
    renderDock();
    renderWorkspace();
    updateClocks();
    toggleDrawer(false);
    closeHomeMenu();
    showToast('Home screen reset to default');
  }

  /* -------------------------------------------------------------
     Responsive Full-Page Scaling & Multi-Page Track Layout
  ------------------------------------------------------------- */
  function getTrackOffsetPx(viewportW, pageIndex) {
    const { pageW, pageGap } = state.layout;
    const step = pageW + pageGap;
    return (viewportW - pageW) / 2 - pageIndex * step;
  }

  function applyTrackPositions(animate = false) {
    if (!animate) {
      els.workspaceTrack.classList.add('dragging');
      els.drawerPagesTrack.classList.add('dragging');
    }

    const wsW = els.workspaceViewport.clientWidth || window.innerWidth;
    const wsX = getTrackOffsetPx(wsW, state.currentPage);
    els.workspaceTrack.style.transform = `translate3d(${wsX.toFixed(2)}px, 0, 0)`;

    const drW = els.drawerAppsPanel.clientWidth || window.innerWidth;
    const drX = getTrackOffsetPx(drW, state.drawerPage);
    els.drawerPagesTrack.style.transform = `translate3d(${drX.toFixed(2)}px, 0, 0)`;

    if (!animate) {
      requestAnimationFrame(() => {
        els.workspaceTrack.classList.remove('dragging');
        els.drawerPagesTrack.classList.remove('dragging');
      });
    }
  }

  function updateResponsiveMetrics() {
    const vpW = Math.max(1, els.screen.clientWidth || window.innerWidth);
    const vpH = Math.max(1, els.screen.clientHeight || window.innerHeight);

    const scale = Math.max(0.55, Math.min(vpH / REF_PAGE_H, vpW / REF_PAGE_W));
    const idealPageW = Math.round(REF_PAGE_W * scale);
    const isMultiPage = vpW > idealPageW + 24;
    const pageW = isMultiPage ? idealPageW : vpW;
    const pageGap = isMultiPage ? Math.round(18 * scale) : 0;

    state.layout = { uiScale: scale, pageW, pageGap, isMultiPage };

    const rootStyle = document.documentElement.style;
    rootStyle.setProperty('--ui-scale', scale.toFixed(4));
    rootStyle.setProperty('--page-w', `${pageW}px`);
    rootStyle.setProperty('--page-gap', `${pageGap}px`);
    els.screen.classList.toggle('multi-page', isMultiPage);

    applyTrackPositions(false);
    syncDrawerTabIndicator();
  }

  /* -------------------------------------------------------------
     ICS Toast Helper
  ------------------------------------------------------------- */
  function showToast(message) {
    try {
      window.fly.toast(message);
    } catch {
      els.toast.textContent = message;
      els.toast.classList.add('show');
      clearTimeout(state.toastTimer);
      state.toastTimer = setTimeout(() => {
        els.toast.classList.remove('show');
      }, 2000);
    }
  }

  /* -------------------------------------------------------------
     Iframe Widget Builder & Status Bar Clock Updater
  ------------------------------------------------------------- */
  function createWidgetIframe(src, title) {
    const iframe = document.createElement('iframe');
    iframe.className = 'widget-iframe';
    iframe.src = src;
    iframe.title = title || 'Widget';
    iframe.setAttribute('scrolling', 'no');
    iframe.setAttribute('frameborder', '0');
    iframe.setAttribute('allowtransparency', 'true');
    iframe.tabIndex = -1;
    return iframe;
  }

  function updateClocks() {
    const now = new Date();
    const hours24 = now.getHours();
    const minutes = now.getMinutes();

    const timeFormat = state.config?.device?.statusBar?.timeFormat || '24h';
    let displayHour = hours24;
    if (timeFormat === '12h') {
      displayHour = hours24 % 12 || 12;
    }
    const hh = String(displayHour).padStart(timeFormat === '24h' ? 2 : 1, '0');
    const mm = String(minutes).padStart(2, '0');
    els.statusTime.textContent = `${hh}:${mm}`;
  }

  /* -------------------------------------------------------------
     Static Image Wallpaper + Subtle Page Parallax
  ------------------------------------------------------------- */
  function applyWallpaper() {
    if (!els.wallpaperLayer) return;
    const src = state.config?.device?.wallpaper || 'resources/wallpaper.png';
    els.wallpaperLayer.style.backgroundImage = `url("${src}")`;
    updateWallpaperParallax(state.currentPage, true);
  }

  function updateWallpaperParallax(pagePos, instant = false) {
    if (!els.wallpaperLayer) return;
    const pages = state.config?.grid?.pages || 1;
    const norm = pages > 1 ? Math.max(0, Math.min(1, pagePos / (pages - 1))) : 0.5;
    const posX = 35 + norm * 30;
    els.wallpaperLayer.classList.toggle('dragging', instant);
    els.wallpaperLayer.style.backgroundPosition = `${posX.toFixed(2)}% 50%`;
  }

  /* -------------------------------------------------------------
     Grid Geometry & Collision Helpers
  ------------------------------------------------------------- */
  function isCellOccupied(page, col, row, ignoreItemId = null) {
    return state.config.homeItems.some((item) => {
      if (item.id === ignoreItemId || item.page !== page) return false;
      const cs = item.colSpan || 1;
      const rs = item.rowSpan || 1;
      return col >= item.col && col < item.col + cs && row >= item.row && row < item.row + rs;
    });
  }

  function canPlaceRect(page, col, row, colSpan, rowSpan, ignoreItemId = null) {
    const { columns, rows } = state.config.grid;
    if (col < 0 || row < 0 || col + colSpan > columns || row + rowSpan > rows) {
      return false;
    }
    for (let r = row; r < row + rowSpan; r++) {
      for (let c = col; c < col + colSpan; c++) {
        if (isCellOccupied(page, c, r, ignoreItemId)) {
          return false;
        }
      }
    }
    return true;
  }

  function findFirstFreeRect(page, colSpan = 1, rowSpan = 1, preferBottom = false) {
    const { columns, rows } = state.config.grid;
    const rowOrder = [];
    for (let r = 0; r <= rows - rowSpan; r++) rowOrder.push(r);
    if (preferBottom) rowOrder.reverse();

    for (const r of rowOrder) {
      for (let c = 0; c <= columns - colSpan; c++) {
        if (canPlaceRect(page, c, r, colSpan, rowSpan)) {
          return { col: c, row: r };
        }
      }
    }
    return null;
  }

  /* -------------------------------------------------------------
     Unified Drag-and-Drop Engine (Widgets, Home Icons, Dock Icons)
  ------------------------------------------------------------- */
  function createDragGhost(item, sourceEl) {
    const ghost = document.createElement('div');
    ghost.className = 'drag-ghost';

    if (item.type === 'widget') {
      const meta = resolveWidgetMeta(item);
      const origRect = sourceEl.getBoundingClientRect();
      const iframeClone = createWidgetIframe(meta.src, meta.name);
      const w = origRect.width ? Math.round(origRect.width) : Math.round(168 * state.layout.uiScale);
      const h = origRect.height ? Math.round(origRect.height) : Math.round(168 * state.layout.uiScale);
      iframeClone.style.width = `${w}px`;
      iframeClone.style.height = `${h}px`;
      ghost.appendChild(iframeClone);
    } else {
      const img = document.createElement('img');
      img.src = item.icon;
      img.alt = item.name || '';
      const ghostIconSize = Math.round(56 * state.layout.uiScale);
      img.style.width = `${ghostIconSize}px`;
      img.style.height = `${ghostIconSize}px`;
      img.style.objectFit = 'contain';
      ghost.appendChild(img);

      if (item.name) {
        const lbl = document.createElement('span');
        lbl.className = 'app-label';
        lbl.textContent = item.name;
        ghost.appendChild(lbl);
      }
    }

    return ghost;
  }

  function attachDraggable(el, options) {
    const {
      sourceType, // 'home' | 'dock'
      item,
      dockIndex = -1,
      onClick,
    } = options;

    let pressTimer = null;
    let holdVisualTimer = null;
    let pointerId = null;
    let startX = 0;
    let startY = 0;
    let lastX = 0;
    let lastY = 0;
    let dragSession = null;

    function clearPendingPress() {
      clearTimeout(pressTimer);
      clearTimeout(holdVisualTimer);
      pressTimer = null;
      holdVisualTimer = null;
      el.classList.remove('holding-to-drag');
    }

    function computeGridTarget(clientX, clientY, colSpan, rowSpan) {
      const pages = els.workspaceTrack.children;
      let targetPageEl = null;
      let targetPageIdx = -1;
      let rect = null;

      for (let i = 0; i < pages.length; i++) {
        const candidate = pages[i];
        const r = candidate.getBoundingClientRect();
        if (
          clientX >= r.left &&
          clientX <= r.right &&
          clientY >= r.top &&
          clientY <= r.bottom
        ) {
          targetPageEl = candidate;
          targetPageIdx = i;
          rect = r;
          break;
        }
      }

      if (!targetPageEl || !rect) return null;

      const style = getComputedStyle(targetPageEl);
      const padL = parseFloat(style.paddingLeft) || 0;
      const padR = parseFloat(style.paddingRight) || 0;
      const padT = parseFloat(style.paddingTop) || 0;
      const padB = parseFloat(style.paddingBottom) || 0;

      const innerW = rect.width - padL - padR;
      const innerH = rect.height - padT - padB;
      const { columns, rows } = state.config.grid;
      const cellW = innerW / columns;
      const cellH = innerH / rows;

      const rx = clientX - (rect.left + padL);
      const ry = clientY - (rect.top + padT);

      const rawCol = Math.round(rx / cellW - colSpan / 2);
      const rawRow = Math.round(ry / cellH - rowSpan / 2);

      const col = Math.max(0, Math.min(columns - colSpan, rawCol));
      const row = Math.max(0, Math.min(rows - rowSpan, rawRow));
      return { page: targetPageIdx, col, row, pageEl: targetPageEl };
    }

    function clearDropVisuals(session) {
      if (session.previewEl) {
        session.previewEl.remove();
        session.previewEl = null;
      }
      if (session.hoveredDockSlot) {
        session.hoveredDockSlot.classList.remove('dock-drop-highlight');
        session.hoveredDockSlot = null;
      }
      els.removeBar.classList.remove('active');
      session.overRemove = false;
      session.gridTarget = null;
      session.gridValid = false;
      session.targetDockIndex = -1;
    }

    function clearEdgeFlip(session) {
      clearTimeout(session.edgeTimer);
      session.edgeTimer = null;
      session.edgeDir = 0;
      els.edgeGlowLeft.classList.remove('active');
      els.edgeGlowRight.classList.remove('active');
    }

    function updateDragPosition(clientX, clientY) {
      if (!dragSession) return;
      const s = dragSession;
      s.lastX = clientX;
      s.lastY = clientY;
      s.ghost.style.left = `${clientX}px`;
      s.ghost.style.top = `${clientY}px`;

      // Edge auto-scroll across home screen pages
      const screenRect = els.screen.getBoundingClientRect();
      const pages = state.config.grid.pages;
      const edgeZone = 26;
      const inWorkspaceY = clientY > screenRect.top + 70 && clientY < screenRect.bottom - 76;
      let desiredDir = 0;
      if (inWorkspaceY && clientX < screenRect.left + edgeZone && state.currentPage > 0) {
        desiredDir = -1;
      } else if (
        inWorkspaceY &&
        clientX > screenRect.right - edgeZone &&
        state.currentPage < pages - 1
      ) {
        desiredDir = 1;
      }

      if (desiredDir !== s.edgeDir) {
        clearEdgeFlip(s);
        if (desiredDir !== 0) {
          s.edgeDir = desiredDir;
          els.edgeGlowLeft.classList.toggle('active', desiredDir === -1);
          els.edgeGlowRight.classList.toggle('active', desiredDir === 1);
          s.edgeTimer = setTimeout(() => {
            if (!dragSession) return;
            goToPage(state.currentPage + desiredDir, true);
            clearEdgeFlip(dragSession);
            updateDragPosition(dragSession.lastX, dragSession.lastY);
          }, 460);
        }
      }

      clearDropVisuals(s);

      // 1. Check Remove Bar at top
      const removeRect = els.removeBar.getBoundingClientRect();
      if (
        clientX >= removeRect.left &&
        clientX <= removeRect.right &&
        clientY >= removeRect.top &&
        clientY <= removeRect.bottom
      ) {
        s.overRemove = true;
        els.removeBar.classList.add('active');
        return;
      }

      // 2. Check Dock slots (for 1x1 app shortcuts and dock icons)
      if (item.type !== 'widget') {
        const dockSlots = els.dock.querySelectorAll('.dock-slot');
        for (let i = 0; i < dockSlots.length; i++) {
          const slotEl = dockSlots[i];
          if (slotEl.dataset.droppable !== 'true') continue;
          const r = slotEl.getBoundingClientRect();
          if (clientX >= r.left && clientX <= r.right && clientY >= r.top && clientY <= r.bottom) {
            s.targetDockIndex = i;
            s.hoveredDockSlot = slotEl;
            slotEl.classList.add('dock-drop-highlight');
            return;
          }
        }
      }

      // 3. Check Workspace Grid Target
      const colSpan = item.colSpan || 1;
      const rowSpan = item.rowSpan || 1;
      const target = computeGridTarget(clientX, clientY, colSpan, rowSpan);
      if (target) {
        const ignoreId = sourceType === 'home' ? item.id : null;
        const valid = canPlaceRect(target.page, target.col, target.row, colSpan, rowSpan, ignoreId);
        s.gridTarget = target;
        s.gridValid = valid;

        const preview = document.createElement('div');
        preview.className = valid ? 'drop-preview' : 'drop-preview invalid';
        preview.style.gridColumn = `${target.col + 1} / span ${colSpan}`;
        preview.style.gridRow = `${target.row + 1} / span ${rowSpan}`;
        target.pageEl.appendChild(preview);
        s.previewEl = preview;
      }
    }

    function beginDrag(clientX, clientY) {
      if (dragSession) return;
      clearPendingPress();
      blurFocusedWidget();
      if (state.cancelWorkspaceSwipe) {
        state.cancelWorkspaceSwipe();
      }

      const ghost = createDragGhost(item, el);
      ghost.style.left = `${clientX}px`;
      ghost.style.top = `${clientY}px`;
      document.body.appendChild(ghost);

      document.body.classList.add('is-dragging');
      els.screen.classList.add('item-dragging');
      el.classList.add('is-drag-source');
      els.removeBar.classList.add('visible');
      els.workspaceTrack.querySelectorAll('.workspace-page').forEach((p) => {
        p.classList.add('show-grid');
      });
      if (item.type !== 'widget') {
        els.dock.classList.add('show-dock-slots');
      }

      dragSession = {
        ghost,
        previewEl: null,
        hoveredDockSlot: null,
        overRemove: false,
        gridTarget: null,
        gridValid: false,
        targetDockIndex: -1,
        edgeTimer: null,
        edgeDir: 0,
        lastX: clientX,
        lastY: clientY,
      };
      state.activeDrag = dragSession;
      updateDragPosition(clientX, clientY);
    }

    function commitAndCleanupDrag() {
      const s = dragSession;
      dragSession = null;
      state.activeDrag = null;
      if (!s) return false;

      clearEdgeFlip(s);

      const { overRemove, gridTarget, gridValid, targetDockIndex } = s;
      clearDropVisuals(s);
      s.ghost.remove();
      document.body.classList.remove('is-dragging');
      els.screen.classList.remove('item-dragging');
      el.classList.remove('is-drag-source');
      els.removeBar.classList.remove('visible');
      els.dock.classList.remove('show-dock-slots');
      els.workspaceTrack.querySelectorAll('.workspace-page').forEach((p) => {
        p.classList.remove('show-grid');
      });

      let changed = false;

      if (overRemove) {
        if (sourceType === 'home') {
          state.config.homeItems = state.config.homeItems.filter((i) => i.id !== item.id);
          changed = true;
          const label = item.type === 'widget' ? 'widget' : item.name;
          showToast(`Removed ${label} from Home`);
        } else if (sourceType === 'dock') {
          state.config.dock[dockIndex] = null;
          changed = true;
          showToast(`Removed ${item.name} from dock`);
        }
      } else if (targetDockIndex !== -1 && item.type !== 'widget') {
        if (sourceType === 'dock' && targetDockIndex !== dockIndex) {
          const targetSlot = state.config.dock[targetDockIndex];
          state.config.dock[targetDockIndex] = state.config.dock[dockIndex];
          state.config.dock[dockIndex] = targetSlot || null;
          changed = true;
        } else if (sourceType === 'home') {
          const displaced = state.config.dock[targetDockIndex];
          state.config.dock[targetDockIndex] = {
            id: item.id,
            name: item.name,
            icon: item.icon,
            action: 'app',
          };
          if (displaced && displaced.action !== 'drawer') {
            item.id = displaced.id;
            item.name = displaced.name;
            item.icon = displaced.icon;
          } else {
            state.config.homeItems = state.config.homeItems.filter((i) => i.id !== item.id);
          }
          changed = true;
        }
      } else if (gridTarget && gridValid) {
        if (sourceType === 'home') {
          if (
            item.page !== gridTarget.page ||
            item.col !== gridTarget.col ||
            item.row !== gridTarget.row
          ) {
            item.page = gridTarget.page;
            item.col = gridTarget.col;
            item.row = gridTarget.row;
            changed = true;
          }
        } else if (sourceType === 'dock') {
          state.config.dock[dockIndex] = null;
          state.config.homeItems.push({
            id: item.id || `app-${Date.now()}`,
            type: 'app',
            name: item.name,
            icon: item.icon,
            page: gridTarget.page,
            col: gridTarget.col,
            row: gridTarget.row,
          });
          changed = true;
        }
      }

      if (changed) {
        saveLayout();
        renderDock();
        renderWorkspace();
      }
      return true;
    }

    function onWindowMove(e) {
      if (pointerId !== e.pointerId) return;
      lastX = e.clientX;
      lastY = e.clientY;

      if (dragSession) {
        e.preventDefault();
        updateDragPosition(e.clientX, e.clientY);
        return;
      }

      const dist = Math.hypot(e.clientX - startX, e.clientY - startY);
      if (dist >= MOVE_CANCEL_PX) {
        clearPendingPress();
        detachWindowListeners();
        pointerId = null;
      }
    }

    function onWindowUp(e) {
      if (pointerId !== e.pointerId) return;
      clearPendingPress();
      detachWindowListeners();
      pointerId = null;

      if (dragSession) {
        commitAndCleanupDrag();
      } else if (Math.hypot(e.clientX - startX, e.clientY - startY) < MOVE_CANCEL_PX && onClick) {
        onClick(e);
      }
    }

    function detachWindowListeners() {
      window.removeEventListener('pointermove', onWindowMove);
      window.removeEventListener('pointerup', onWindowUp);
      window.removeEventListener('pointercancel', onWindowUp);
    }

    el.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 || state.activeDrag) return;
      pointerId = e.pointerId;
      startX = e.clientX;
      startY = e.clientY;
      lastX = e.clientX;
      lastY = e.clientY;

      window.addEventListener('pointermove', onWindowMove, { passive: false });
      window.addEventListener('pointerup', onWindowUp);
      window.addEventListener('pointercancel', onWindowUp);

      const holdVisualDelay = Math.min(180, Math.round(PICKUP_HOLD_MS * 0.4));
      document.documentElement.style.setProperty(
        '--hold-anim-ms',
        `${Math.max(100, PICKUP_HOLD_MS - holdVisualDelay)}ms`
      );
      holdVisualTimer = setTimeout(() => {
        if (pointerId === e.pointerId && !dragSession) {
          el.classList.add('holding-to-drag');
        }
      }, holdVisualDelay);

      pressTimer = setTimeout(() => {
        if (pointerId === e.pointerId && !dragSession) {
          beginDrag(lastX, lastY);
        }
      }, PICKUP_HOLD_MS);
    });
  }

  /* -------------------------------------------------------------
     Render Home Screen Pages & Dock from Config
  ------------------------------------------------------------- */
  function renderDock() {
    els.dock.innerHTML = '';
    state.config.dock.forEach((item, index) => {
      const slot = document.createElement('div');
      slot.className = 'dock-slot';
      slot.dataset.dockIndex = String(index);
      const isDrawer = item && item.action === 'drawer';
      slot.dataset.droppable = String(!isDrawer);

      if (item) {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'dock-btn';
        btn.dataset.id = item.id;
        btn.dataset.dockIndex = String(index);
        btn.dataset.draggable = String(!isDrawer);
        btn.setAttribute('aria-label', item.name);
        btn.title = isDrawer ? item.name : `${item.name} (Hold 2s to move)`;

        const img = document.createElement('img');
        img.className = 'dock-icon';
        img.src = item.icon;
        img.alt = item.name;
        img.draggable = false;
        btn.appendChild(img);

        if (isDrawer) {
          btn.addEventListener('click', () => toggleDrawer(true));
        } else {
          attachDraggable(btn, {
            sourceType: 'dock',
            item,
            dockIndex: index,
            onClick: () => showToast(`Opening ${item.name}…`),
          });
        }

        slot.appendChild(btn);
      }

      els.dock.appendChild(slot);
    });
  }

  function blurFocusedWidget() {
    if (!state.focusedWidgetEl) return;
    state.focusedWidgetEl.classList.remove('widget-focused');
    state.focusedWidgetEl = null;
  }

  function focusInteractiveWidget(wrap, iframe) {
    blurFocusedWidget();
    wrap.classList.add('widget-focused');
    state.focusedWidgetEl = wrap;
    try {
      iframe.contentWindow?.focus();
      iframe.contentWindow?.postMessage({ type: 'widget-focus' }, '*');
    } catch (_) {
      // Ignore cross-origin focus restrictions
    }
  }

  function renderWorkspace() {
    const { columns, rows, pages } = state.config.grid;
    els.workspaceTrack.innerHTML = '';

    for (let p = 0; p < pages; p++) {
      const pageEl = document.createElement('div');
      pageEl.className = 'workspace-page';
      pageEl.dataset.page = String(p);
      pageEl.style.gridTemplateColumns = `repeat(${columns}, 1fr)`;
      pageEl.style.gridTemplateRows = `repeat(${rows}, 1fr)`;

      for (let r = 0; r < rows; r++) {
        for (let c = 0; c < columns; c++) {
          const cell = document.createElement('div');
          cell.className = 'grid-cell';
          cell.dataset.page = String(p);
          cell.dataset.col = String(c);
          cell.dataset.row = String(r);
          cell.style.gridColumn = String(c + 1);
          cell.style.gridRow = String(r + 1);
          pageEl.appendChild(cell);
        }
      }

      const pageItems = state.config.homeItems.filter((item) => item.page === p);
      pageItems.forEach((item) => {
        const colSpan = item.colSpan || 1;
        const rowSpan = item.rowSpan || 1;

        if (item.type === 'widget') {
          const meta = resolveWidgetMeta(item);
          if (!meta.src) return;

          const wrap = document.createElement('div');
          wrap.className = meta.interactive
            ? 'widget-container interactive-widget'
            : 'widget-container';
          wrap.dataset.itemId = item.id;
          wrap.style.gridColumn = `${item.col + 1} / span ${colSpan}`;
          wrap.style.gridRow = `${item.row + 1} / span ${rowSpan}`;
          wrap.style.zIndex = '2';
          wrap.title = `${meta.name} (Hold to move)`;

          const iframe = createWidgetIframe(meta.src, meta.name);
          wrap.appendChild(iframe);

          attachDraggable(wrap, {
            sourceType: 'home',
            item,
            onClick: () => {
              if (meta.interactive) {
                focusInteractiveWidget(wrap, iframe);
              } else {
                showToast(`Opening ${meta.name}…`);
              }
            },
          });

          pageEl.appendChild(wrap);
        } else if (item.type === 'app') {
          const btn = document.createElement('button');
          btn.type = 'button';
          btn.className = 'app-shortcut';
          btn.dataset.itemId = item.id;
          btn.style.gridColumn = `${item.col + 1} / span ${colSpan}`;
          btn.style.gridRow = `${item.row + 1} / span ${rowSpan}`;
          btn.style.zIndex = '3';
          btn.title = `${item.name} (Hold 2s to move)`;

          const iconWrap = document.createElement('span');
          iconWrap.className = 'app-icon-wrap';
          const img = document.createElement('img');
          img.className = 'app-icon-img';
          img.src = item.icon;
          img.alt = item.name;
          img.draggable = false;
          iconWrap.appendChild(img);

          const label = document.createElement('span');
          label.className = 'app-label';
          label.textContent = item.name;

          btn.appendChild(iconWrap);
          btn.appendChild(label);

          attachDraggable(btn, {
            sourceType: 'home',
            item,
            onClick: () => showToast(`Opening ${item.name}…`),
          });

          pageEl.appendChild(btn);
        }
      });

      els.workspaceTrack.appendChild(pageEl);
    }

    updateClocks();
    els.workspaceTrack.classList.add('dragging');
    goToPage(state.currentPage, false, false);
    requestAnimationFrame(() => els.workspaceTrack.classList.remove('dragging'));
  }

  /* -------------------------------------------------------------
     Workspace Page Navigation & Swipe Physics
  ------------------------------------------------------------- */
  function setHomePagesOutline(visible, autoHideMs = 0) {
    clearTimeout(state.homeOutlineTimer);
    state.homeOutlineTimer = null;
    els.screen.classList.toggle('home-pages-active', visible);
    if (visible && autoHideMs > 0) {
      state.homeOutlineTimer = setTimeout(() => {
        els.screen.classList.remove('home-pages-active');
      }, autoHideMs);
    }
  }

  function setDrawerPagesOutline(visible, autoHideMs = 0) {
    clearTimeout(state.drawerOutlineTimer);
    state.drawerOutlineTimer = null;
    els.screen.classList.toggle('drawer-pages-active', visible);
    if (visible && autoHideMs > 0) {
      state.drawerOutlineTimer = setTimeout(() => {
        els.screen.classList.remove('drawer-pages-active');
      }, autoHideMs);
    }
  }

  function showPageIndicator() {
    const pages = state.config.grid.pages;
    const segmentWidth = 100 / pages;
    els.pageIndicatorGlow.style.width = `${segmentWidth}%`;
    els.pageIndicatorGlow.style.left = `${state.currentPage * segmentWidth}%`;
    els.pageIndicatorGlow.classList.add('visible');

    clearTimeout(state.indicatorTimer);
    state.indicatorTimer = setTimeout(() => {
      els.pageIndicatorGlow.classList.remove('visible');
    }, 950);
  }

  function goToPage(pageIndex, animateIndicator = true, persist = true) {
    const pages = state.config.grid.pages;
    const nextPage = Math.max(0, Math.min(pages - 1, pageIndex));
    const pageChanged = nextPage !== state.currentPage;
    state.currentPage = nextPage;

    const wsW = els.workspaceViewport.clientWidth || window.innerWidth;
    const tx = getTrackOffsetPx(wsW, state.currentPage);
    els.workspaceTrack.style.transform = `translate3d(${tx.toFixed(2)}px, 0, 0)`;

    Array.from(els.workspaceTrack.children).forEach((pageEl, idx) => {
      pageEl.classList.toggle('is-active-page', idx === state.currentPage);
    });

    updateWallpaperParallax(state.currentPage, false);
    if (animateIndicator) {
      showPageIndicator();
      setHomePagesOutline(true, 700);
    }
    if (persist && pageChanged) {
      saveLayout();
    }
  }

  function initWorkspaceSwipe() {
    let activePointerId = null;
    let isSwiping = false;
    let startedOnItem = false;
    let startX = 0;
    let startY = 0;
    let deltaX = 0;
    let moved = false;
    let emptyHoldTimer = null;
    let emptyRingTimer = null;
    let emptyRingEl = null;
    let openedMenuFromHold = false;

    function clearEmptyHold() {
      clearTimeout(emptyHoldTimer);
      clearTimeout(emptyRingTimer);
      emptyHoldTimer = null;
      emptyRingTimer = null;
      if (emptyRingEl) {
        emptyRingEl.remove();
        emptyRingEl = null;
      }
    }

    function detachSwipeListeners() {
      window.removeEventListener('pointermove', onSwipeMove);
      window.removeEventListener('pointerup', onSwipeEnd);
      window.removeEventListener('pointercancel', onSwipeEnd);
    }

    function cancelSwipe() {
      clearEmptyHold();
      if (activePointerId === null && !isSwiping) return;
      activePointerId = null;
      const wasSwiping = isSwiping;
      isSwiping = false;
      detachSwipeListeners();
      els.workspaceTrack.classList.remove('dragging');
      if (wasSwiping) {
        goToPage(state.currentPage, false, false);
        setHomePagesOutline(false);
      }
    }

    state.cancelWorkspaceSwipe = cancelSwipe;

    function onSwipeMove(e) {
      if (e.pointerId !== activePointerId) return;
      if (state.activeDrag || state.homeMenuOpen) {
        cancelSwipe();
        return;
      }

      deltaX = e.clientX - startX;
      const deltaY = e.clientY - startY;

      if (!isSwiping) {
        if (Math.hypot(deltaX, deltaY) >= MOVE_CANCEL_PX) {
          moved = true;
          clearEmptyHold();
          if (Math.abs(deltaX) >= Math.abs(deltaY) * 0.7) {
            isSwiping = true;
            els.workspaceTrack.classList.add('dragging');
            setHomePagesOutline(true, 0);
          }
        }
      }

      if (!isSwiping) return;

      const wsW = els.workspaceViewport.clientWidth || window.innerWidth;
      const step = state.layout.pageW + state.layout.pageGap;
      const pages = state.config.grid.pages;
      let resistance = 1;
      if (
        (state.currentPage === 0 && deltaX > 0) ||
        (state.currentPage === pages - 1 && deltaX < 0)
      ) {
        resistance = 0.28;
      }
      const baseTx = getTrackOffsetPx(wsW, state.currentPage);
      const tx = baseTx + deltaX * resistance;
      els.workspaceTrack.style.transform = `translate3d(${tx.toFixed(2)}px, 0, 0)`;
      if (pages > 1) {
        updateWallpaperParallax(state.currentPage - (deltaX * resistance) / step, true);
      }
    }

    function onSwipeEnd(e) {
      if (e.pointerId !== activePointerId) return;
      clearEmptyHold();
      activePointerId = null;
      detachSwipeListeners();
      els.workspaceTrack.classList.remove('dragging');

      if (state.activeDrag || openedMenuFromHold) {
        openedMenuFromHold = false;
        isSwiping = false;
        return;
      }

      if (isSwiping) {
        isSwiping = false;
        const step = state.layout.pageW + state.layout.pageGap;
        if (Math.abs(deltaX) > state.layout.pageW * 0.18) {
          let pageDelta = deltaX < 0 ? 1 : -1;
          if (Math.abs(deltaX) > step * 1.25) {
            pageDelta = Math.round(-deltaX / step);
          }
          goToPage(state.currentPage + pageDelta, true, true);
        } else {
          goToPage(state.currentPage, Math.abs(deltaX) > 10, false);
          setHomePagesOutline(true, 450);
        }
      } else if (!moved && !startedOnItem && e) {
        blurFocusedWidget();
        const clickedPageEl = e.target.closest?.('.workspace-page');
        const clickedPage = clickedPageEl ? Number(clickedPageEl.dataset.page) : NaN;
        if (
          state.layout.isMultiPage &&
          Number.isInteger(clickedPage) &&
          clickedPage !== state.currentPage
        ) {
          goToPage(clickedPage, true, true);
        }
      }
    }

    els.workspaceViewport.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 || state.activeDrag || state.homeMenuOpen) return;
      activePointerId = e.pointerId;
      isSwiping = false;
      moved = false;
      openedMenuFromHold = false;
      startedOnItem = Boolean(e.target.closest('.app-shortcut, .widget-container'));
      startX = e.clientX;
      startY = e.clientY;
      deltaX = 0;

      window.addEventListener('pointermove', onSwipeMove);
      window.addEventListener('pointerup', onSwipeEnd);
      window.addEventListener('pointercancel', onSwipeEnd);

      if (!startedOnItem) {
        emptyRingTimer = setTimeout(() => {
          if (activePointerId === e.pointerId && !moved && !state.activeDrag) {
            emptyRingEl = document.createElement('div');
            emptyRingEl.className = 'empty-hold-ring';
            emptyRingEl.style.left = `${startX}px`;
            emptyRingEl.style.top = `${startY}px`;
            document.body.appendChild(emptyRingEl);
          }
        }, 160);

        emptyHoldTimer = setTimeout(() => {
          if (activePointerId === e.pointerId && !moved && !state.activeDrag) {
            openedMenuFromHold = true;
            clearEmptyHold();
            openHomeMenu();
          }
        }, EMPTY_HOLD_MS);
      }
    });

    // Right-click on empty home screen also opens the Holo options popup
    els.workspaceViewport.addEventListener('contextmenu', (e) => {
      if (e.target.closest('.app-shortcut, .widget-container')) return;
      e.preventDefault();
      if (!state.activeDrag && !state.drawerOpen) {
        openHomeMenu();
      }
    });
  }

  /* -------------------------------------------------------------
     Android 4.0 ICS Home Screen Options Popup Menu
  ------------------------------------------------------------- */
  function syncHomeMenuBadges() {
    const is24h = (state.config?.device?.statusBar?.timeFormat || '24h') === '24h';
    if (els.menuTimeBadge) {
      els.menuTimeBadge.textContent = is24h ? 'ON' : 'OFF';
      els.menuTimeBadge.classList.toggle('off', !is24h);
    }
  }

  function openHomeMenu() {
    if (!els.homeOptionsOverlay) return;
    syncHomeMenuBadges();
    state.homeMenuOpen = true;
    els.homeOptionsOverlay.hidden = false;
    els.homeOptionsOverlay.setAttribute('aria-hidden', 'false');
    requestAnimationFrame(() => {
      els.homeOptionsOverlay.classList.add('open');
    });
  }

  function closeHomeMenu(immediate = false) {
    if (!els.homeOptionsOverlay || !state.homeMenuOpen) return;
    state.homeMenuOpen = false;
    els.homeOptionsOverlay.classList.remove('open');
    els.homeOptionsOverlay.setAttribute('aria-hidden', 'true');
    if (immediate) {
      els.homeOptionsOverlay.hidden = true;
      return;
    }
    setTimeout(() => {
      if (!state.homeMenuOpen) {
        els.homeOptionsOverlay.hidden = true;
      }
    }, 170);
  }

  function initHomeOptionsMenu() {
    if (!els.homeOptionsOverlay) return;

    els.homeOptionsOverlay.addEventListener('click', (e) => {
      if (e.target === els.homeOptionsOverlay) {
        closeHomeMenu();
      }
    });

    if (els.homeOptionsCancel) {
      els.homeOptionsCancel.addEventListener('click', closeHomeMenu);
    }

    els.homeOptionsOverlay.querySelectorAll('.holo-dialog-item').forEach((btn) => {
      btn.addEventListener('click', () => {
        const action = btn.dataset.action;
        if (action === 'add-apps') {
          closeHomeMenu(true);
          toggleDrawer(true);
          updateDrawerPage(0, false);
        } else if (action === 'add-widgets') {
          closeHomeMenu(true);
          toggleDrawer(true);
          updateDrawerPage(state.drawerAppsPageCount, false);
        } else if (action === 'toggle-time') {
          if (!state.config.device) state.config.device = {};
          if (!state.config.device.statusBar) state.config.device.statusBar = {};
          const next = state.config.device.statusBar.timeFormat === '12h' ? '24h' : '12h';
          state.config.device.statusBar.timeFormat = next;
          updateClocks();
          syncHomeMenuBadges();
          saveLayout();
          showToast(next === '24h' ? 'Switched to 24-hour clock' : 'Switched to 12-hour clock');
        } else if (action === 'reset-layout') {
          resetLayoutToDefault();
        }
      });
    });
  }

  /* -------------------------------------------------------------
     Android 4.0 ICS App Drawer
  ------------------------------------------------------------- */
  function toggleDrawer(open) {
    state.drawerOpen = typeof open === 'boolean' ? open : !state.drawerOpen;
    els.screen.classList.toggle('drawer-open', state.drawerOpen);
    els.appDrawer.setAttribute('aria-hidden', String(!state.drawerOpen));
    if (state.drawerOpen) {
      updateDrawerPage(state.drawerPage, false);
      syncDrawerTabIndicator();
    } else {
      setDrawerPagesOutline(false);
    }
  }

  function addAppToHome(app) {
    const free = findFirstFreeRect(state.currentPage, 1, 1, true);
    if (!free) {
      showToast('No room left on this Home screen');
      return;
    }
    state.config.homeItems.push({
      id: `${app.id}-${Date.now()}`,
      type: 'app',
      name: app.name,
      icon: app.icon,
      page: state.currentPage,
      col: free.col,
      row: free.row,
    });
    saveLayout();
    renderWorkspace();
    toggleDrawer(false);
    showToast(`Added ${app.name} to Home screen`);
  }

  function addWidgetToHome(widgetDef) {
    const colSpan = widgetDef.colSpan || 2;
    const rowSpan = widgetDef.rowSpan || 2;
    const free = findFirstFreeRect(state.currentPage, colSpan, rowSpan, false);
    if (!free) {
      showToast(`No ${colSpan}×${rowSpan} room left on this Home screen`);
      return;
    }

    state.config.homeItems.push({
      id: `${widgetDef.id}-${Date.now()}`,
      type: 'widget',
      name: widgetDef.name,
      widgetType: widgetDef.id,
      src: widgetDef.src,
      interactive: Boolean(widgetDef.interactive),
      page: state.currentPage,
      col: free.col,
      row: free.row,
      colSpan,
      rowSpan,
    });
    saveLayout();
    renderWorkspace();
    toggleDrawer(false);
    showToast(`Added ${widgetDef.name} widget`);
  }

  function renderAppDrawer() {
    const apps = state.config.drawerApps || [];
    const widgets = state.config.drawerWidgets || [];
    const perPage = 20;
    const widgetsPerPage = 4;
    state.drawerAppsPageCount = Math.max(1, Math.ceil(apps.length / perPage));
    const widgetPagesCount = Math.max(1, Math.ceil(widgets.length / widgetsPerPage));
    state.drawerTotalPages = state.drawerAppsPageCount + widgetPagesCount;
    els.drawerPagesTrack.innerHTML = '';

    for (let p = 0; p < state.drawerAppsPageCount; p++) {
      const pageEl = document.createElement('div');
      pageEl.className = 'drawer-page';
      pageEl.dataset.section = 'apps';
      const slice = apps.slice(p * perPage, (p + 1) * perPage);

      slice.forEach((app) => {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'drawer-app-item';
        btn.title = `${app.name} (Hold or Shift+Click to add to Home)`;

        const iconWrap = document.createElement('span');
        iconWrap.className = 'app-icon-wrap';
        const img = document.createElement('img');
        img.className = 'app-icon-img';
        img.src = app.icon;
        img.alt = app.name;
        img.draggable = false;
        iconWrap.appendChild(img);

        const label = document.createElement('span');
        label.className = 'app-label';
        label.textContent = app.name;

        btn.appendChild(iconWrap);
        btn.appendChild(label);

        let longPressTimer = null;
        let triggeredLongPress = false;
        let pressPointerId = null;
        let pressStartX = 0;
        let pressStartY = 0;

        function cancelAppPress() {
          clearTimeout(longPressTimer);
          longPressTimer = null;
          pressPointerId = null;
          window.removeEventListener('pointermove', onAppPressMove);
          window.removeEventListener('pointerup', cancelAppPress);
          window.removeEventListener('pointercancel', cancelAppPress);
        }

        function onAppPressMove(ev) {
          if (ev.pointerId !== pressPointerId) return;
          if (Math.hypot(ev.clientX - pressStartX, ev.clientY - pressStartY) >= MOVE_CANCEL_PX) {
            cancelAppPress();
          }
        }

        btn.addEventListener('pointerdown', (e) => {
          if (e.button !== 0) return;
          triggeredLongPress = false;
          pressPointerId = e.pointerId;
          pressStartX = e.clientX;
          pressStartY = e.clientY;
          window.addEventListener('pointermove', onAppPressMove);
          window.addEventListener('pointerup', cancelAppPress);
          window.addEventListener('pointercancel', cancelAppPress);
          longPressTimer = setTimeout(() => {
            triggeredLongPress = true;
            cancelAppPress();
            addAppToHome(app);
          }, 420);
        });

        btn.addEventListener('click', (e) => {
          if (triggeredLongPress || state.suppressDrawerClick) {
            triggeredLongPress = false;
            return;
          }
          if (e.shiftKey) {
            addAppToHome(app);
          } else {
            showToast(`Opening ${app.name}…`);
          }
        });

        pageEl.appendChild(btn);
      });

      els.drawerPagesTrack.appendChild(pageEl);
    }

    // Append unified WIDGETS page(s) loaded from drawer-widgets.json onto the same carousel track
    for (let wp = 0; wp < widgetPagesCount; wp++) {
      const widgetsPage = document.createElement('div');
      widgetsPage.className = 'drawer-page drawer-widgets-page';
      widgetsPage.dataset.section = 'widgets';
      const wSlice = widgets.slice(wp * widgetsPerPage, (wp + 1) * widgetsPerPage);

      wSlice.forEach((widgetDef) => {
        const card = document.createElement('div');
        card.className = 'widget-picker-card';
        card.dataset.widgetId = widgetDef.id;
        card.tabIndex = 0;
        card.setAttribute('role', 'button');

        const title = document.createElement('div');
        title.className = 'widget-picker-title';
        title.textContent = widgetDef.name;

        const size = document.createElement('div');
        size.className = 'widget-picker-size';
        size.textContent = `${widgetDef.colSpan || 2} × ${widgetDef.rowSpan || 2}`;

        const preview = document.createElement('div');
        preview.className = 'widget-picker-preview';
        preview.appendChild(createWidgetIframe(widgetDef.src, `${widgetDef.name} preview`));

        const hint = document.createElement('div');
        hint.className = 'widget-picker-hint';
        hint.textContent = 'Tap to place on home screen';

        card.appendChild(title);
        card.appendChild(size);
        card.appendChild(preview);
        card.appendChild(hint);

        card.addEventListener('click', () => {
          if (state.suppressDrawerClick) return;
          addWidgetToHome(widgetDef);
        });
        card.addEventListener('keydown', (e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            addWidgetToHome(widgetDef);
          }
        });

        widgetsPage.appendChild(card);
      });

      els.drawerPagesTrack.appendChild(widgetsPage);
    }

    updateClocks();
    updateDrawerPage(0, false);
  }

  function ensureDrawerTabIndicator() {
    if (els.drawerTabIndicator && els.drawerTabIndicator.isConnected) {
      return els.drawerTabIndicator;
    }
    const tabsContainer = document.querySelector('.drawer-tabs');
    if (!tabsContainer) return null;
    let indicator = tabsContainer.querySelector('.drawer-tab-indicator');
    if (!indicator) {
      indicator = document.createElement('div');
      indicator.className = 'drawer-tab-indicator';
      indicator.id = 'drawer-tab-indicator';
      indicator.setAttribute('aria-hidden', 'true');
      tabsContainer.appendChild(indicator);
    }
    els.drawerTabIndicator = indicator;
    return indicator;
  }

  function syncDrawerTabIndicator() {
    const indicator = ensureDrawerTabIndicator();
    if (!indicator) return;
    const activeBtn = Array.from(els.drawerTabs).find((b) => b.dataset.tab === state.drawerTab);
    if (!activeBtn) return;
    const inset = Math.round(4 * state.layout.uiScale);
    const left = activeBtn.offsetLeft + inset;
    const width = Math.max(0, activeBtn.offsetWidth - inset * 2);
    indicator.style.left = `${left}px`;
    indicator.style.width = `${width}px`;
  }

  function syncDrawerTabUI(tab) {
    state.drawerTab = tab;
    els.drawerTabs.forEach((b) => {
      const active = b.dataset.tab === tab;
      b.classList.toggle('active', active);
      b.setAttribute('aria-selected', String(active));
    });
    syncDrawerTabIndicator();
  }

  function updateDrawerPage(pageIndex, showOutline = true) {
    state.drawerPage = Math.max(0, Math.min(state.drawerTotalPages - 1, pageIndex));
    const drW = els.drawerAppsPanel.clientWidth || window.innerWidth;
    const tx = getTrackOffsetPx(drW, state.drawerPage);
    els.drawerPagesTrack.style.transform = `translate3d(${tx.toFixed(2)}px, 0, 0)`;

    Array.from(els.drawerPagesTrack.children).forEach((pageEl, idx) => {
      pageEl.classList.toggle('is-active-drawer-page', idx === state.drawerPage);
    });

    const tab = state.drawerPage >= state.drawerAppsPageCount ? 'widgets' : 'apps';
    syncDrawerTabUI(tab);

    const segW = 100 / state.drawerTotalPages;
    els.drawerPageIndicator.style.width = `${segW}%`;
    els.drawerPageIndicator.style.left = `${state.drawerPage * segW}%`;

    if (showOutline && state.drawerOpen) {
      setDrawerPagesOutline(true, 650);
    }
  }

  function initDrawerControls() {
    els.drawerCloseBtn.addEventListener('click', () => toggleDrawer(false));

    els.drawerTabs.forEach((tabBtn) => {
      tabBtn.addEventListener('click', () => {
        const tab = tabBtn.dataset.tab;
        if (tab === 'widgets') {
          updateDrawerPage(state.drawerAppsPageCount, true);
        } else {
          updateDrawerPage(0, true);
        }
      });
    });

    els.drawerPageIndicator.parentElement.addEventListener('click', (e) => {
      const rect = e.currentTarget.getBoundingClientRect();
      const ratio = (e.clientX - rect.left) / rect.width;
      const target = Math.floor(ratio * state.drawerTotalPages);
      updateDrawerPage(target, true);
    });

    // Single unified live horizontal swipe across APPS and WIDGETS pages
    let drawerPointerId = null;
    let drawerStartX = 0;
    let drawerStartY = 0;
    let drawerDeltaX = 0;
    let drawerSwiping = false;

    function detachDrawerSwipe() {
      window.removeEventListener('pointermove', onDrawerSwipeMove);
      window.removeEventListener('pointerup', onDrawerSwipeEnd);
      window.removeEventListener('pointercancel', onDrawerSwipeEnd);
    }

    function onDrawerSwipeMove(e) {
      if (e.pointerId !== drawerPointerId) return;
      drawerDeltaX = e.clientX - drawerStartX;
      const deltaY = e.clientY - drawerStartY;

      if (!drawerSwiping) {
        if (
          Math.hypot(drawerDeltaX, deltaY) >= MOVE_CANCEL_PX &&
          Math.abs(drawerDeltaX) >= Math.abs(deltaY) * 0.7
        ) {
          drawerSwiping = true;
          state.suppressDrawerClick = true;
          els.drawerPagesTrack.classList.add('dragging');
          setDrawerPagesOutline(true, 0);
        }
      }

      if (!drawerSwiping) return;

      const drW = els.drawerAppsPanel.clientWidth || window.innerWidth;
      const step = state.layout.pageW + state.layout.pageGap;
      const atStart = state.drawerPage === 0 && drawerDeltaX > 0;
      const atEnd = state.drawerPage === state.drawerTotalPages - 1 && drawerDeltaX < 0;
      const resistance = atStart || atEnd ? 0.3 : 1;
      const baseTx = getTrackOffsetPx(drW, state.drawerPage);
      const tx = baseTx + drawerDeltaX * resistance;
      els.drawerPagesTrack.style.transform = `translate3d(${tx.toFixed(2)}px, 0, 0)`;

      // Live-preview tab highlight when crossing the Apps <-> Widgets boundary
      const projectedPage = Math.max(
        0,
        Math.min(state.drawerTotalPages - 1, Math.round(state.drawerPage - drawerDeltaX / step))
      );
      const projectedTab = projectedPage >= state.drawerAppsPageCount ? 'widgets' : 'apps';
      if (projectedTab !== state.drawerTab) {
        syncDrawerTabUI(projectedTab);
      }
    }

    function onDrawerSwipeEnd(e) {
      if (e.pointerId !== drawerPointerId) return;
      drawerPointerId = null;
      detachDrawerSwipe();
      els.drawerPagesTrack.classList.remove('dragging');

      if (drawerSwiping) {
        drawerSwiping = false;
        const step = state.layout.pageW + state.layout.pageGap;
        if (Math.abs(drawerDeltaX) > state.layout.pageW * 0.16) {
          let pageDelta = drawerDeltaX < 0 ? 1 : -1;
          if (Math.abs(drawerDeltaX) > step * 1.25) {
            pageDelta = Math.round(-drawerDeltaX / step);
          }
          updateDrawerPage(state.drawerPage + pageDelta, true);
        } else {
          updateDrawerPage(state.drawerPage, false);
          setDrawerPagesOutline(true, 450);
        }
        setTimeout(() => {
          state.suppressDrawerClick = false;
        }, 60);
      }
    }

    els.drawerAppsPanel.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 || drawerPointerId !== null) return;
      drawerPointerId = e.pointerId;
      drawerStartX = e.clientX;
      drawerStartY = e.clientY;
      drawerDeltaX = 0;
      drawerSwiping = false;
      window.addEventListener('pointermove', onDrawerSwipeMove);
      window.addEventListener('pointerup', onDrawerSwipeEnd);
      window.addEventListener('pointercancel', onDrawerSwipeEnd);
    });

    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') {
        if (state.homeMenuOpen) {
          closeHomeMenu();
        } else if (state.drawerOpen) {
          toggleDrawer(false);
        } else if (state.focusedWidgetEl) {
          blurFocusedWidget();
        }
      } else if (state.homeMenuOpen || state.focusedWidgetEl) {
        return;
      } else if (state.drawerOpen) {
        if (e.key === 'ArrowLeft') {
          updateDrawerPage(state.drawerPage - 1, true);
        } else if (e.key === 'ArrowRight') {
          updateDrawerPage(state.drawerPage + 1, true);
        }
      } else {
        if (e.key === 'ArrowLeft') goToPage(state.currentPage - 1, true, true);
        if (e.key === 'ArrowRight') goToPage(state.currentPage + 1, true, true);
      }
    });

    window.addEventListener('message', (e) => {
      if (e.data && e.data.type === 'widget-blur') {
        blurFocusedWidget();
      }
    });

    document.addEventListener('pointerdown', (e) => {
      if (state.focusedWidgetEl && !state.focusedWidgetEl.contains(e.target)) {
        blurFocusedWidget();
      }
    });
  }

  /* -------------------------------------------------------------
     Bootstrap
  ------------------------------------------------------------- */
  async function init() {
    state.defaultConfig = await loadBaseConfig();
    state.config = structuredClone(state.defaultConfig);
    state.currentPage = state.config.grid?.defaultPage ?? 2;

    const saved = loadSavedLayout(state.defaultConfig);
    if (saved) {
      state.config.homeItems = saved.homeItems;
      state.config.dock = saved.dock;
      state.currentPage = saved.currentPage;
      if (saved.timeFormat && state.config.device?.statusBar) {
        state.config.device.statusBar.timeFormat = saved.timeFormat;
      }
    }

    updateResponsiveMetrics();
    window.addEventListener('resize', updateResponsiveMetrics);

    applyWallpaper();
    renderDock();
    renderWorkspace();
    renderAppDrawer();
    initWorkspaceSwipe();
    initHomeOptionsMenu();
    initDrawerControls();

    updateResponsiveMetrics();
    updateClocks();
    setInterval(updateClocks, 1000);
  }

  init();
})();
