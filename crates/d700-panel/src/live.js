(function () {
  // Header is live from the panel link; the tabs below are still mock-up data.
  var bands = document.querySelectorAll('.strip .bd');
  var demo = document.querySelector('.demo');
  var app = document.querySelector('.app small');
  if (app) app.textContent = 'Companion · live header';
  var bar = document.createElement('div');
  bar.style.cssText = 'display:flex;gap:8px;align-items:center;margin-left:auto;padding-bottom:6px;font-size:12px;color:#8892a2';
  bar.innerHTML = '<span>Panel link keys:</span>' +
    [['t:-10','−10'],['t:-1','−1'],['t:1','+1'],['t:10','+10'],['vfo','VFO'],['mr','MR'],['call','CALL'],['tone','TONE'],['low','LOW'],['ctrl_a','Control A'],['ctrl_b','Control B'],['tx_a','TX A'],['tx_b','TX B'],['rev','REV'],['scan_start','Scan'],['scan_stop','Stop scan'],['f','F'],['f_long','F (1 s)'],['pm','PM'],['menu','MNU'],['ok','OK'],['mhz','MHz'],['mute','MUTE']]
      .map(function (k) { return '<button data-k="' + k[0] + '" style="padding:5px 12px;border-radius:7px;border:0;background:#252b35;color:#c3cde0;cursor:pointer">' + k[1] + '</button>'; }).join('') +
    '<span id="lv-msg" style="min-width:90px"></span>';
  var barHidden = bar; // superseded by the control panel below
  bar.addEventListener('click', function (e) {
    var k = e.target.getAttribute && e.target.getAttribute('data-k');
    if (!k) return;
    fetch(k.indexOf('t:') === 0 ? '/tune/' + k.slice(2) : '/key/' + k, { method: 'POST', headers: { 'X-D700': '1' } })
      .then(function (r) { return r.text(); })
      .then(function (t) { document.getElementById('lv-msg').textContent = k + ': ' + t; });
  });
  var ft = document.querySelectorAll('.foot span');
  if (ft[0]) ft[0].textContent = 'Live from the panel jack: header, Memories, APRS and Visual scan. The Satellite tab has no data source yet.';
  if (ft[2]) ft[2].textContent = 'Link: panel jack, 57600 8N1, 5 V logic';
  function mhz(hz) { return hz == null ? '—' : (hz / 1e6).toFixed(3); }
  function pill(t, cls) { return '<span class="b ' + (cls || '') + '">' + t + '</span>'; }
  function draw(i, hz, text, open, ctrl, tx, xmit) {
    var b = bands[i]; if (!b) return;
    b.querySelector('.f').innerHTML = mhz(hz) + '<small> MHz</small>';
    var d = b.querySelector('div');
    d.innerHTML = pill(text ? text : 'VFO', 'on') + pill(open == null ? 'SQL ?' : (open ? 'SQL OPEN' : 'SQL CLOSED'), open ? 'g' : '') +
      (ctrl === (i ? 'B' : 'A') ? pill('CTRL', 'y') : '') + (tx === (i ? 'B' : 'A') ? pill('PTT', 'y') : '') + (xmit ? pill('TX', 'y') : '');
  }
  function poll() {
    fetch('/state').then(function (r) { return r.json(); }).then(function (s) {
      draw(0, s.freq_a_hz, s.text_a, s.squelch_open_a, s.control_band, s.tx_band, s.transmitting_a);
      draw(1, s.freq_b_hz, s.text_b, s.squelch_open_b, s.control_band, s.tx_band, s.transmitting_b);
      if (demo) {
        demo.textContent = 'LIVE · PANEL LINK' + (s.scanning ? ' · SCANNING' : '') + (s.reverse_a ? ' · REV' : '') + (s.menu ? ' · MENU ' + s.menu + ' ' + (s.menu_value || '') : '') + (s.memory_channel != null && s.memory_marker !== '0' ? ' · CH ' + s.memory_channel : '');
        demo.style.cssText = 'background:#1f3b2b;color:#6fe3a0';
      }
    }).catch(function () {
      if (demo) { demo.textContent = 'LINK LOST'; demo.style.cssText = 'background:#3a1212;color:#ff8a8a'; }
    });
  }

  // ---- Memories tab: live channel table (scan the radio's stored channels, click a row to recall it) ----
  var memCard = document.querySelector('#mem .card'), memTab = memCard && memCard.querySelector('table');
  function esc(x) { return String(x).replace(/[&<>"]/g, function (c) { return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]; }); }
  function sleep(ms) { return new Promise(function (r) { setTimeout(r, ms); }); }
  function post(u) { return fetch(u, { method: 'POST', headers: { 'X-D700': '1' } }).then(function (r) { return r.text(); }); }
  function cur() { return fetch('/state').then(function (r) { return r.json(); }); }
  function f(s, k) { return (s.fields || {})[k] || ''; }
  async function until(pred, ms) { var t0 = Date.now(); while (Date.now() - t0 < (ms || 4000)) { var s = await cur(); if (pred(s)) return s; await sleep(250); } return null; }
  function chNum(s) { var p = f(s, 'P'); return /^0/.test(p) && p.length > 1 ? parseInt(p.slice(1), 10) : NaN; }
  var rows = [], busy = false;
  function drawMem(msg) {
    if (!memTab) return;
    memTab.innerHTML = '<tr><th>CH</th><th>NAME</th><th>RX</th><th>SHIFT</th><th>TONE</th><th>MODE</th></tr>' + rows.map(function (r) {
      return '<tr data-ch="' + r.ch + '" style="cursor:pointer"><td>' + String(r.ch).padStart(3, '0') + '</td><td>' + esc(r.name) + '</td><td class=m>' + esc(r.mhz) + '</td><td>' + r.shift + '</td><td>' + r.tone + '</td><td>' + r.mode + '</td></tr>';
    }).join('') + (rows.length ? '' : '<tr><td colspan=6 style="color:#5d6778">no channels read yet</td></tr>');
    var h = memCard.querySelector('h3'); h.innerHTML = 'MEMORY CHANNELS <em>' + esc(msg || (rows.length + ' stored channels read from the radio · click a row to recall')) + '</em> <button id="mscan" style="margin-left:10px;padding:4px 10px;border:0;border-radius:6px;background:#252b35;color:#c3cde0;cursor:pointer">' + (busy ? 'scanning…' : 'scan radio') + '</button>';
  }
  async function scanMem() {
    if (busy) return; busy = true; rows = []; drawMem('scanning…');
    try {
      await post('/key/vfo'); await sleep(900); await post('/key/mr');
      var s = await until(function (x) { return chNum(x) > 0; }, 4000);
      if (!s) { busy = false; drawMem('memory mode not reached'); return; }
      var seen = {};
      for (var i = 0; i < 60; i++) {
        s = await cur(); var ch = chNum(s); if (!(ch > 0) || seen[ch]) break; seen[ch] = 1;
        var n = f(s, 'N');
        rows.push({ ch: ch, name: f(s, 'R').slice(1).trim(), mhz: n.slice(1).trim().replace(/\u0015/g, '.'), shift: ['—', '+', '−'][f(s, 'D')] || '?', tone: ['—', 'TONE', 'CT', 'DCS'][f(s, '@')] || '?', mode: n.indexOf('\u0015') >= 0 ? 'AM' : 'FM' });
        drawMem('scanning… ' + rows.length);
        var prev = f(s, 'P'); await post('/tune/1'); await until(function (x) { return f(x, 'P') !== prev; }, 4000); await sleep(300);
      }
    } catch (e) { }
    rows.sort(function (a, b) { return a.ch - b.ch; });
    busy = false; drawMem();
  }
  async function recall(n) {
    await post('/key/mr'); await sleep(900);
    for (var i = 0; i < 60; i++) { var s = await cur(); if (chNum(s) === n) { drawMem('channel ' + n + ' recalled'); return; } var prev = f(s, 'P'); await post('/tune/1'); await until(function (x) { return f(x, 'P') !== prev; }, 4000); }
    drawMem('channel ' + n + ' not found');
  }
  if (memCard) {
    drawMem();
    memCard.addEventListener('click', function (e) {
      if (e.target.id === 'mscan') scanMem();
      else { var tr = e.target.closest && e.target.closest('tr[data-ch]'); if (tr && !busy) recall(parseInt(tr.dataset.ch, 10)); }
    });
    var side = document.querySelectorAll('#mem .card'); for (var q = 1; q < side.length; q++) side[q].style.opacity = '.45';
  }

  // ---- APRS tab: the radio's own screens (list, detail, messages, terminal, position) driven over the link ----
  var ap = document.getElementById('aprs');
  var btnCss = 'padding:5px 11px;border:0;border-radius:6px;background:#252b35;color:#c3cde0;cursor:pointer;margin:2px 4px 2px 0';
  function B(id, t) { return '<button data-a="' + id + '" style="' + btnCss + '">' + t + '</button>'; }
  if (ap) {
    ap.style.gridTemplateRows = 'auto'; ap.style.gridTemplateColumns = '1fr 380px';
    ap.innerHTML = '<div class=card><h3>RADIO SCREEN <em id="ap-mode"></em></h3><pre id="ap-scr" style="min-height:260px;margin:0 0 12px;background:#0c1a22;border:1px solid #2b3a4d;border-radius:8px;padding:12px;font:13px/1.5 ui-monospace,monospace;color:#dbe2ea;white-space:pre-wrap"></pre><div id="ap-keys">' +
      B('tnc', 'TNC on / mode / off') + B('list', 'LIST') + B('msg', 'MSG') + B('pos', 'POS') + B('term', 'TERMINAL') + B('exit', 'exit (F)') + '<br>' +
      B('up', 'row −') + B('down', 'row +') + B('ok', 'OK / detail') + B('view', 'second view') + B('page', 'page') +
      '</div><div class=note style="margin-top:10px">These are the radio’s own APRS screens, read over the panel link. The TNC key cycles off → APRS → packet → off (a few seconds each). Leave a screen with exit (F) before turning the TNC off.</div></div>' +
      '<div style="display:grid;gap:14px;align-content:start"><div class=card><h3>STATUS</h3><div class=kv id="ap-kv" style="grid-template-columns:110px 1fr"></div></div>' +
      '<div class=card><h3>MY BEACON <em>menus 3-1 … 3-P</em></h3><div class=note>Callsign, path, comment, beacon timing and the other APRS menu items are read and edited under Settings backup on the engineering page (/head). The map needs station positions, which the radio shows only as text on its position screen.</div></div></div>';
    ap.addEventListener('click', async function (e) {
      var a = e.target.dataset && e.target.dataset.a; if (!a) return;
      var seq = { tnc: ['f_long', 'mr'], list: ['f_long', 'tone'], msg: ['f_long', 'mute'], pos: ['f_long', 'ok'], term: ['f_long', 'rev'], exit: ['f'], ok: ['ok'], view: ['low'], page: ['vfo'] }[a];
      if (a === 'up') await post('/tune/-1'); else if (a === 'down') await post('/tune/1');
      else if (seq) for (var i = 0; i < seq.length; i++) { await post('/key/' + seq[i]); await sleep(i ? 300 : 700); }
    });
  }
  function scrText(s) {
    var L = s.lines || {}, m = f(s, '2'), out = [];
    function rows(c) { var o = L[c] || {}; return Object.keys(o).sort().map(function (k) { return o[k].replace(/_+$/, '').trimEnd(); }); }
    if (m === '3') out = rows('o'); else if (m === 'N') out = rows('`'); else if (m === 'O' || m === 'P') out = rows('r');
    else if (m === 'W' || m === 'G') out = rows('y'); else if (m === 'L' || m === 'H') out = ['position screen (no row text on the link)'];
    return out.join('\n') || '—';
  }
  var MODES = { '0': 'main screen', '1': 'TNC main screen', '2': 'menu', '3': 'station list', N: 'station detail', O: 'messages', P: 'messages', W: 'terminal', G: 'packet terminal', L: 'position', H: 'position (packet)', '4': 'visual scan' };
  function drawAprs(s) {
    var scr = document.getElementById('ap-scr'); if (!scr) return;
    document.getElementById('ap-mode').textContent = MODES[f(s, '2')] || ('screen ' + f(s, '2'));
    scr.textContent = scrText(s);
    var tnc = f(s, 'Z') === '1' ? (f(s, '3') === '2' ? 'packet mode' : 'APRS mode') : 'off';
    document.getElementById('ap-kv').innerHTML = '<span>TNC</span><b>' + tnc + '</b><span>Screen</span><b>' + esc(MODES[f(s, '2')] || f(s, '2')) + '</b><span>Pending key</span><b>' + ({ '0': '—', '1': 'F', '2': 'F held', '8': 'PM' }[f(s, '4')] || esc(f(s, '4'))) + '</b>';
  }

  // ---- Visual scan tab: 61 bars the radio reports around band A's frequency ----
  var sc = document.getElementById('scan'), peakHold = {}, maxSeen = 0;
  if (sc) {
    var cards = sc.querySelectorAll('.card');
    cards[0].querySelector('h3').innerHTML = 'VISUAL SCAN <em>61 positions around the control band’s frequency · levels as the radio reports them</em>';
    cards[0].querySelector('.note').innerHTML = '<span id="sc-l"></span><span id="sc-c"></span><span id="sc-r"></span>';
    cards[1].innerHTML = '<h3>SETTINGS</h3><div class=kv id="sc-kv" style="grid-template-columns:110px 1fr"></div>';
    cards[2].innerHTML = '<div style="margin-bottom:10px"><button data-s="go" style="' + btnCss + '">start scan (F, VISUAL)</button><button data-s="stop" style="' + btnCss + '">stop</button><button data-s="clr" style="' + btnCss + '">clear peaks</button></div><div class=note>The radio does the scanning and reports one level per position (centre = position 1E). The scale and the frequency spacing between positions are not verified yet: they need a real signal, so the labels show positions, not MHz.</div>';
    sc.addEventListener('click', async function (e) {
      var a = e.target.dataset && e.target.dataset.s; if (!a) return;
      if (a === 'clr') { peakHold = {}; maxSeen = 0; return; }
      await post('/key/f'); await sleep(600); await post('/key/mute');
    });
  }
  function drawScan(s) {
    var cv = document.getElementById('cv'); if (!cv) return;
    var g = cv.getContext('2d'), W = cv.width, H = cv.height, n = 61, bw = W / n, vis = {};
    (s.visual || []).forEach(function (v) { vis[v[0]] = v[1]; if (v[1] > maxSeen) maxSeen = v[1]; if (!(peakHold[v[0]] >= v[1])) peakHold[v[0]] = v[1]; });
    var top = Math.max(7, maxSeen);
    g.fillStyle = '#0c1a22'; g.fillRect(0, 0, W, H);
    for (var i = 0; i < n; i++) {
      var l = vis[i] || 0, ph = peakHold[i] || 0, x = i * bw;
      g.fillStyle = i === 30 ? '#e8c547' : '#3b82f6'; var h = (l / top) * (H - 20); g.fillRect(x + 1, H - 6 - h, bw - 2, h + 2);
      if (ph) { g.fillStyle = '#3ddc84'; g.fillRect(x + 1, H - 8 - (ph / top) * (H - 20), bw - 2, 2); }
    }
    var f0 = s.freq_a_hz == null ? '—' : (s.freq_a_hz / 1e6).toFixed(3);
    ['sc-l', 'sc-c', 'sc-r'].forEach(function (id, k) { var el = document.getElementById(id); if (el) el.textContent = ['position 00', 'centre (1E) = ' + f0 + ' MHz', 'position 3C'][k]; });
    var kv = document.getElementById('sc-kv');
    if (kv) kv.innerHTML = '<span>Scan</span><b>' + (f(s, '2') === '4' ? 'running' : 'stopped') + '</b><span>Positions</span>61 (menu 1-9-2)<span>Levels seen</span>0 to ' + maxSeen + '<span>Peak</span><b>' + (maxSeen ? 'position ' + Object.keys(peakHold).reduce(function (a, k) { return peakHold[k] > (peakHold[a] || 0) ? k : a; }, 30).toString() : 'none (quiet band)') + '</b>';
  }
  var chips = Array.prototype.filter.call(document.querySelectorAll('.b'), function (e) { return /^(TNC APRS|DIGI ON)$/.test(e.textContent); });
  function drawChips(s) {
    var on = f(s, 'Z') === '1';
    chips.forEach(function (c) { if (c.textContent === 'DIGI ON' || /^TNC/.test(c.textContent)) { c.dataset.k = c.dataset.k || c.textContent; } });
    chips.forEach(function (c) { if (c.dataset.k === 'DIGI ON') c.style.display = 'none'; else { c.style.display = on ? '' : 'none'; c.textContent = on ? (f(s, '3') === '2' ? 'TNC PACKET' : 'TNC APRS') : 'TNC APRS'; } });
  }
  setInterval(function () { cur().then(function (s) { drawAprs(s); drawScan(s); drawChips(s); }).catch(function () { }); }, 700);

  // ---- Satellite tab: no data source on the panel link, so it says so instead of showing invented passes ----
  var st = document.getElementById('sat');
  if (st) {
    st.style.gridTemplateColumns = '1fr';
    st.innerHTML = '<div class=card><h3>SATELLITE <em>not available yet</em></h3><div class=note style="font-size:13px;line-height:1.7">The radio sends nothing about satellites over the panel link, so this tab needs data from outside: orbital elements (TLE) and your locator, to predict passes and the Doppler shift. That part is not built. The radio itself can already be set up for a pass from the Memories tab (FM only, 5 kHz steps) and the engineering page (tone, shift).</div></div>';
  }

  // ---- Control panel (always visible): tuning, step, go-to frequency, VFO/MR/CALL, squelch, volume ----
  var tabsEl = document.querySelector('.tabs');
  var ctl = document.createElement('div');
  var cc = 'padding:7px 13px;border:0;border-radius:7px;background:#252b35;color:#c3cde0;cursor:pointer;font-size:13px';
  function CB(a, t, x) { return '<button data-c="' + a + '" style="' + cc + (x || '') + '">' + t + '</button>'; }
  function SL(id, label, max, val) { return '<label style="display:flex;align-items:center;gap:8px;font-size:12px;color:#8892a2;white-space:nowrap">' + label + '<input type="range" id="' + id + '" min="0" max="' + max + '" value="' + val + '" style="width:120px"><b id="' + id + 'v" style="min-width:20px;color:#c3cde0">' + val + '</b></label>'; }
  ctl.style.cssText = 'background:#161a21;border-bottom:1px solid #2a3039;padding:10px 16px;display:flex;flex-wrap:wrap;gap:10px 22px;align-items:center';
  ctl.innerHTML =
    '<div style="display:flex;gap:6px;align-items:center"><span style="font-size:11px;letter-spacing:.12em;color:#8892a2;margin-right:4px">TUNE</span>' + CB('t-10', '−10') + CB('t-1', '◀ −1') + CB('t1', '+1 ▶') + CB('t10', '+10') +
    '<span style="font-size:12px;color:#8892a2;margin-left:6px">step</span><b id="c-step" style="min-width:58px;font-size:13px">—</b>' + CB('s-1', 'smaller') + CB('s1', 'larger') + '</div>' +
    '<div style="display:flex;gap:6px;align-items:center"><span style="font-size:11px;letter-spacing:.12em;color:#8892a2">GO TO</span><input id="c-go" value="" placeholder="MHz" size="9" style="background:#0b0e12;color:#e6e9ef;border:1px solid #2a3039;border-radius:7px;padding:6px 8px">' + CB('go', 'go') + '<span id="c-gomsg" style="font-size:12px;color:#8892a2;min-width:120px"></span></div>' +
    '<div style="display:flex;gap:6px;align-items:center"><span style="font-size:11px;letter-spacing:.12em;color:#8892a2">MODE</span>' + CB('k-vfo', 'VFO') + CB('k-mr', 'MR') + CB('k-call', 'CALL') + CB('k-mhz', 'MHz') + CB('k-ctrl_a', 'control A') + CB('k-ctrl_b', 'control B') + '</div>' +
    '<div style="display:flex;gap:6px;align-items:center"><span style="font-size:11px;letter-spacing:.12em;color:#8892a2">TONE &amp; POWER</span>' + CB('k-tone', 'TONE') + CB('k-rev', 'REV') + CB('k-low', 'power') + CB('k-mute', 'MUTE') + '</div>' +
    '<div style="display:flex;gap:6px;align-items:center;flex-wrap:wrap"><span style="font-size:11px;letter-spacing:.12em;color:#8892a2">KEYS</span>' + CB('k-tx_a', 'TX A') + CB('k-tx_b', 'TX B') + CB('k-scan_start', 'scan') + CB('k-scan_stop', 'stop scan') + CB('k-f', 'F') + CB('k-f_long', 'F (1 s)') + CB('k-pm', 'PM') + CB('k-menu', 'MNU') + CB('k-ok', 'OK') + CB('k-esc', 'ESC') + '</div>' +
    '<div style="display:flex;gap:18px;align-items:center;flex-wrap:wrap">' + SL('c-sqa', 'Squelch A', 63, 16) + SL('c-sqb', 'Squelch B', 63, 16) + SL('c-v1', 'Volume A', 24, 0) + SL('c-v3', 'Volume B', 24, 0) + '</div>';

  tabsEl.insertAdjacentElement('afterend', ctl);
  var css = document.createElement('style');
  css.textContent = 'body{width:100%!important;height:100vh!important;grid-template-rows:74px 40px auto minmax(0,1fr) 26px!important}.page{overflow:auto}.strip{overflow:hidden}';
  document.head.appendChild(css);
  var stepTxt = document.getElementById('c-step');
  function ctrlHz(s) { return s.control_band === 'B' ? s.freq_b_hz : s.freq_a_hz; }
  async function measureStep() { // one knob click up and one back; only in VFO, only when not transmitting
    var s = await cur(); if (s.transmitting_a || s.transmitting_b || f(s, '2') !== '0') return;
    var h0 = ctrlHz(s); if (h0 == null) return;
    await post('/tune/1'); await sleep(900); var s2 = await cur(); var d = ctrlHz(s2) - h0;
    await post('/tune/-1'); await sleep(700);
    stepTxt.textContent = d > 0 ? (d / 1000) + ' kHz' : '—';
  }
  setTimeout(measureStep, 2500);
  ctl.addEventListener('click', async function (e) {
    var a = e.target.dataset && e.target.dataset.c; if (!a) return;
    if (a[0] === 't') { await post('/tune/' + a.slice(1)); }
    else if (a[0] === 's') { await post('/step/' + a.slice(1)); await sleep(1200); measureStep(); }
    else if (a[0] === 'k') { await post('/key/' + a.slice(2)); }
    else if (a === 'go') {
      var m = document.getElementById('c-gomsg'), want = Math.round(parseFloat(document.getElementById('c-go').value) * 1e6);
      if (!(want > 0)) { m.textContent = 'enter MHz'; return; }
      var s = await cur(), start = ctrlHz(s); if (start == null) { m.textContent = 'no frequency'; return; }
      m.textContent = 'learning step…'; await post('/tune/1'); await sleep(900); var s2 = await cur(); var step = ctrlHz(s2) - start;
      if (step <= 0) { m.textContent = 'step not learnt (use VFO mode)'; return; }
      stepTxt.textContent = (step / 1000) + ' kHz';
      var left = Math.round((want - ctrlHz(s2)) / step);
      while (left !== 0) { var n = Math.max(-127, Math.min(127, left)); await post('/tune/' + n); left -= n; await sleep(700); }
      await sleep(800); var s3 = await cur(); m.textContent = 'now ' + (ctrlHz(s3) / 1e6).toFixed(4) + ' MHz' + (Math.abs(ctrlHz(s3) - want) > step / 2 ? ' (target not on a step)' : '');
    }
  });
  [['c-sqa', '/squelch/a/'], ['c-sqb', '/squelch/b/'], ['c-v1', '/volume/c1/'], ['c-v3', '/volume/c3/']].forEach(function (p) {
    var e = document.getElementById(p[0]), v = document.getElementById(p[0] + 'v'), key = 'd700.' + p[0];
    function save() { try { localStorage.setItem(key, e.value); } catch (x) { } }
    var saved = null; try { saved = localStorage.getItem(key); } catch (x) { }
    if (saved !== null && saved !== '') { e.value = saved; v.textContent = e.value; setTimeout(function () { post(p[1] + e.value); }, 3000); }
    e.addEventListener('input', function () { v.textContent = e.value; });
    e.addEventListener('change', function () { save(); post(p[1] + e.value); });
    var wt = null;
    e.addEventListener('wheel', function (ev) {
      ev.preventDefault();
      var st = ev.shiftKey ? 5 : 1, nv = Math.max(+e.min, Math.min(+e.max, +e.value + (ev.deltaY < 0 ? st : -st)));
      if (nv === +e.value) return;
      e.value = nv; v.textContent = nv;
      clearTimeout(wt); wt = setTimeout(function () { save(); post(p[1] + e.value); }, 120);
    }, { passive: false });
    e.title = 'mouse wheel: ±1 (Shift: ±5)';
  });
  // mouse wheel over a band's frequency tunes the control band
  Array.prototype.forEach.call(bands, function (b) { b.addEventListener('wheel', function (ev) { ev.preventDefault(); post('/tune/' + (ev.deltaY < 0 ? 1 : -1)); }, { passive: false }); b.style.cursor = 'ns-resize'; b.title = 'wheel = tune the control band'; });
  poll(); setInterval(poll, 500);
})();
