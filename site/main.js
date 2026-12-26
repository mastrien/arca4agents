{
  const root = document.documentElement;
  const I18N = window.ARCA_I18N;
  const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const store = {
    get(k) { try { return localStorage.getItem(k); } catch (e) { return null; } },
    set(k, v) { try { localStorage.setItem(k, v); } catch (e) {} },
  };

  // Idioma: a escolha salva; sem escolha, o idioma do navegador (português ou, fora isso, inglês).
  let lang = store.get('arca-lang');
  if (lang !== 'pt' && lang !== 'en') {
    const pref = (navigator.languages && navigator.languages[0]) || navigator.language || 'pt';
    lang = /^pt\b/i.test(pref) ? 'pt' : 'en';
  }
  const T = () => I18N.js[lang];

  // Troca um texto com fade curto; sem animação quando o sistema pede menos movimento.
  function swapText(el, text, animate) {
    if (el._next === text || (el._next === undefined && el.textContent === text)) return;
    el._next = text;
    clearTimeout(el._timer);
    if (!animate || reduce) { el.textContent = text; el.classList.remove('out'); return; }
    el.classList.add('out');
    el._timer = setTimeout(() => { el.textContent = el._next; el.classList.remove('out'); }, 220);
  }

  // ---- Tema ----
  const themeBtn = document.getElementById('theme-toggle');
  const systemDark = () => window.matchMedia('(prefers-color-scheme: dark)').matches;
  const isDark = () => root.dataset.theme ? root.dataset.theme === 'dark' : systemDark();
  const labelTheme = () => {
    const label = isDark() ? T().toLight : T().toDark;
    themeBtn.setAttribute('aria-label', label);
    themeBtn.title = label;
  };
  themeBtn.addEventListener('click', () => {
    const next = isDark() ? 'light' : 'dark';
    root.dataset.theme = next;
    store.set('arca-theme', next);
    labelTheme();
  });

  // ---- Animação do fluxo ----
  const HOLD = [2400, 2400, 2400, 4200];
  const TICK = 50;
  const stage = document.getElementById('stage');
  const stepBtns = [...stage.querySelectorAll('.step')];
  const $ = (id) => document.getElementById(id);
  const el = {
    phoneTyped: $('phone-typed'), termTyped: $('term-typed'), phoneStatus: $('phone-status'),
    syncText: $('sync-text'), agentText: $('agent-text'), caption: $('caption'),
    phoneNew: $('phone-new'), pcNew: $('pc-new'),
  };
  let step = 0, typed = 0, hold = 0, auto = !reduce, visible = true;

  const textFor = (s) => (s === 0 ? T().phoneText : s === 2 ? T().termText : '');

  function render(animate) {
    const t = T();
    const full = textFor(step);
    stage.dataset.step = String(step);
    stage.classList.toggle('typed', typed >= full.length);
    stepBtns.forEach((b, i) => b.setAttribute('aria-pressed', String(i === step)));
    el.phoneTyped.textContent = step === 0 ? t.phoneText.slice(0, typed) : '';
    el.termTyped.textContent = step === 2 ? t.termText.slice(0, typed) : step === 3 ? t.termText : '';
    el.phoneNew.classList.toggle('show', step > 0 || typed >= t.phoneText.length);
    el.pcNew.classList.toggle('show', step >= 1);
    swapText(el.phoneStatus, step >= 1 ? t.synced : t.offline, animate);
    swapText(el.syncText, step >= 1 ? t.syncNow : t.syncLater, animate);
    swapText(el.agentText, step >= 3 ? t.agentWorking : t.agentWaiting, animate);
    swapText(el.caption, t.captions[step], animate);
  }

  function go(s, complete) {
    step = s;
    typed = complete ? textFor(s).length : 0;
    hold = 0;
    render(true);
  }

  stepBtns.forEach((b) => b.addEventListener('click', () => { auto = false; go(Number(b.dataset.go), true); }));
  $('replay').addEventListener('click', () => { auto = true; go(0, false); });

  // Só anima quando o palco está visível na tela.
  if ('IntersectionObserver' in window) {
    const io = new IntersectionObserver((entries) => { visible = entries[0].isIntersecting; }, { threshold: 0.2 });
    io.observe(stage);
  }

  setInterval(() => {
    if (!auto || !visible || document.hidden) return;
    if (typed < textFor(step).length) { typed++; render(true); return; }
    hold += TICK;
    if (hold >= HOLD[step]) go((step + 1) % 4, false);
  }, TICK);

  // ---- Idioma ----
  const langBtn = $('lang-toggle');
  // Botão de copiar: só ícone; o texto vai para aria-label e title (e para o leitor de tela pelo aria-live).
  const COPY_ICONS = {
    copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V6a2 2 0 0 1 2-2h9"/>',
    copied: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
    noAccess: '<path d="M6 6l12 12M18 6L6 18"/>',
  };
  function setCopy(btn, state) {
    btn._state = state;
    btn.classList.toggle('done', state === 'copied');
    btn.innerHTML = '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">' + COPY_ICONS[state] + '</svg>';
    btn.setAttribute('aria-label', T()[state]);
    btn.title = T()[state];
  }

  function applyLang(animate) {
    const en = I18N.en;
    document.querySelectorAll('[data-i18n], [data-i18n-html]').forEach((node) => {
      const asHtml = node.hasAttribute('data-i18n-html');
      const key = asHtml ? node.dataset.i18nHtml : node.dataset.i18n;
      if (node.dataset.pt === undefined) node.dataset.pt = asHtml ? node.innerHTML : node.textContent;
      const value = lang === 'en' ? en[key] : node.dataset.pt;
      if (value === undefined) return;
      if (asHtml) node.innerHTML = value; else node.textContent = value;
    });
    for (const [data, attr] of [['i18nAria', 'aria-label'], ['i18nTitle', 'title']]) {
      document.querySelectorAll(`[data-${data === 'i18nAria' ? 'i18n-aria' : 'i18n-title'}]`).forEach((node) => {
        const saved = 'pt' + attr.replace('-', '');
        if (node.dataset[saved] === undefined) node.dataset[saved] = node.getAttribute(attr) || '';
        node.setAttribute(attr, lang === 'en' ? en[node.dataset[data]] : node.dataset[saved]);
      });
    }
    root.lang = lang === 'en' ? 'en' : 'pt-BR';
    langBtn.textContent = T().langShort;
    langBtn.lang = lang === 'en' ? 'pt-BR' : 'en';
    langBtn.setAttribute('aria-label', T().langLabel);
    langBtn.title = T().langLabel;
    document.querySelectorAll('.copy').forEach((b) => setCopy(b, b._state || 'copy'));
    labelTheme();
    typed = Math.min(typed, textFor(step).length);
    render(animate);
  }
  langBtn.addEventListener('click', () => {
    lang = lang === 'en' ? 'pt' : 'en';
    store.set('arca-lang', lang);
    applyLang(false);
  });

  // ---- Abas (sistema no download, agente no cartão do MCP) ----
  function selectTab(tab, focus) {
    const group = [...tab.closest('[role="tablist"]').querySelectorAll('[role="tab"]')];
    group.forEach((t) => {
      const on = t === tab;
      t.setAttribute('aria-selected', String(on));
      t.tabIndex = on ? 0 : -1;
      $(t.getAttribute('aria-controls')).hidden = !on;
    });
    if (focus) tab.focus();
  }
  document.querySelectorAll('[role="tablist"]').forEach((list) => {
    const tabs = [...list.querySelectorAll('[role="tab"]')];
    tabs.forEach((t, i) => {
      t.addEventListener('click', () => selectTab(t, false));
      t.addEventListener('keydown', (e) => {
        const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
        if (e.key === 'Home') { e.preventDefault(); selectTab(tabs[0], true); }
        else if (e.key === 'End') { e.preventDefault(); selectTab(tabs[tabs.length - 1], true); }
        else if (d) { e.preventDefault(); selectTab(tabs[(i + d + tabs.length) % tabs.length], true); }
      });
    });
  });
  // Abre a aba do sistema de quem visita.
  const ua = navigator.userAgent;
  if (/Android/i.test(ua)) selectTab($('tab-android'), false);
  else if (/Linux/i.test(ua)) selectTab($('tab-linux'), false);

  // ---- Copiar ----
  document.querySelectorAll('.copy').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const text = btn.dataset.copy || btn.parentElement.querySelector('code').textContent;
      try {
        await navigator.clipboard.writeText(text);
        setCopy(btn, 'copied');
      } catch (e) {
        setCopy(btn, 'noAccess');
      }
      clearTimeout(btn._timer);
      btn._timer = setTimeout(() => setCopy(btn, 'copy'), 1800);
    });
  });

  // ---- Links diretos para os arquivos da última versão ----
  // Os nomes do app e do APK levam a versão (Arca.for.Agents_0.13.2_x64-setup.exe), então
  // releases/latest/download/<nome> não serve. Sem a API (offline, limite de requisições),
  // os botões continuam levando para a página da release.
  const assetLinks = document.querySelectorAll('a[data-asset]');
  if (assetLinks.length && window.fetch) {
    fetch('https://api.github.com/repos/mastrien/arca4agents/releases/latest', { headers: { Accept: 'application/vnd.github+json' } })
      .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
      .then((release) => {
        assetLinks.forEach((a) => {
          const re = new RegExp(a.dataset.asset);
          const asset = (release.assets || []).find((x) => re.test(x.name));
          if (asset) a.href = asset.browser_download_url;
        });
      })
      .catch(() => {});
  }

  if (reduce) { step = 3; typed = 0; }
  applyLang(false);
  if (reduce) go(3, true);
}
