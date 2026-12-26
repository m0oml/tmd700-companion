(function () {
  // Header is live from the panel link; the tabs below are still mock-up data.
  var bands = document.querySelectorAll('.strip .bd');
  var demo = document.querySelector('.demo');
  var app = document.querySelector('.app small');
  if (app) app.textContent = 'Companion · live header';
  var bar = document.createElement('div');
  bar.style.cssText = 'display:flex;gap:8px;align-items:center;margin-left:auto;padding-bottom:6px;font-size:12px;color:#8892a2';
  bar.innerHTML = '<span>Panel link keys:</span>' +
    [['t:-10','−10'],['t:-1','−1'],['t:1','+1'],['t:10','+10'],['vfo','VFO'],['mr','MR'],['call','CALL'],['tone','TONE'],['low','LOW'],['ctrl_a','Control A'],['ctrl_b','Control B'],['single_a','Single band A'],['single_b','Single band B'],['rev','REV'],['scan_start','Scan'],['scan_stop','Stop scan'],['f','F'],['f_long','F (1 s)'],['pm','PM'],['menu','MNU'],['ok','OK'],['mhz','MHz'],['mute','MUTE']]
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
        demo.textContent = 'LIVE · PANEL LINK' + (s.fields && /^[1-5]/.test(s.fields['7'] || '') ? ' · PM ' + s.fields['7'][0] : '') + (s.scanning ? ' · SCANNING' : '') + (s.reverse_a ? ' · REV' : '') + (s.menu ? ' · MENU ' + s.menu + ' ' + (s.menu_value || '') : '') + (s.memory_channel != null && s.memory_marker !== '0' ? ' · CH ' + s.memory_channel : '');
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
  var pmOffArmed = 0;
  function post(u) {
    // F while a PM recall is pending switches PM off (the radio then boots into its plain settings). The server
    // refuses it with 409; pressing F again within 5 s confirms.
    if (u === '/key/f' && Date.now() < pmOffArmed) { pmOffArmed = 0; u = '/key/pm_off'; }
    return fetch(u, { method: 'POST', headers: { 'X-D700': '1' } }).then(function (r) {
      return r.text().then(function (t) {
        if (r.status === 409) { pmOffArmed = Date.now() + 5000; var m = document.getElementById('c-gomsg') || document.getElementById('lv-msg'); if (m) { m.style.color = '#e8a33d'; m.textContent = 'F now = PM OFF. Press F again within 5 s to confirm.'; setTimeout(function () { if (m.textContent.indexOf('PM OFF') > -1) m.textContent = ''; }, 5200); } }
        return t;
      });
    });
  }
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
      B('up', 'row up') + B('down', 'row down') + B('ok', 'OK / detail') + B('view', 'second view') + B('page', 'page') +
      '</div><div class=note style="margin-top:10px">These are the radio’s own APRS screens, read over the panel link. The TNC key cycles off → APRS → packet → off (a few seconds each). Leave a screen with exit (F) before turning the TNC off.</div></div>' +
      '<div style="display:grid;gap:14px;align-content:start"><div class=card><h3>STATUS</h3><div class=kv id="ap-kv" style="grid-template-columns:110px 1fr"></div></div>' +
      '<div class=card><h3>MY BEACON <em>menus 3-1 … 3-P</em></h3><div class=note>Callsign, path, comment, beacon timing and the other APRS menu items are read and edited under Settings backup on the engineering page (/head). The map needs station positions, which the radio shows only as text on its position screen.</div></div></div>';
    ap.addEventListener('click', async function (e) {
      var a = e.target.dataset && e.target.dataset.a; if (!a) return;
      var seq = { tnc: ['f_long', 'mr'], list: ['f_long', 'tone'], msg: ['f_long', 'mute'], pos: ['f_long', 'ok'], term: ['f_long', 'rev'], exit: ['f'], ok: ['ok'], view: ['low'], page: ['vfo'] }[a];
      if (a === 'up') await post('/tune/1'); else if (a === 'down') await post('/tune/-1');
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
    var m = f(s, '2'), L = s.lines || {};
    if (m === '3' && L.o) {
      var cur = parseInt((f(s, 'o') || '')[0], 10) || 1, o = L.o;
      scr.innerHTML = Object.keys(o).sort().map(function (k) {
        var t = o[k].replace(/_+$/, '').trimEnd();
        return '<div style="padding:0 6px;border-radius:4px;' + (+k === cur ? 'background:#2b4a6d;color:#fff' : '') + '">' + esc(t) + '</div>';
      }).join('');
    } else if (m === 'N' && L['`']) {
      var d = L['`'], g = function (k) { return esc((d[k] || '').replace(/\u00df/g, '\u00b0').replace(/_+$/, '').trim()); };
      var ex = g('C'), extraLabel = /^from:/.test(ex) ? 'Object from' : /^pw/.test(ex) ? 'PHG (power, height, gain)' : /^cse/.test(ex) ? 'Course and speed' : 'Extra';
      if (/^from:/.test(ex)) ex = ex.slice(5);
      var rowsD = [['Station', g('1')], ['Type', g('B')], ['Heard', g('2')], ['Packet', g('0')], ['Grid', g('4')], ['Distance', g('5')], ['Bearing', g('A') === '---' ? '---' : g('A') + '°'], ['Latitude', g('7')], ['Longitude', g('8')], [extraLabel, ex], ['Comment', g('9')], ['Raw field 3', g('3')]];
      scr.innerHTML = '<div style="display:grid;grid-template-columns:150px 1fr;gap:3px 12px">' + rowsD.map(function (r) { return '<span style="color:#8892a2">' + r[0] + '</span><b style="font-weight:600;overflow-wrap:anywhere">' + (r[1] || '—') + '</b>'; }).join('') + '</div>';
    } else scr.textContent = scrText(s);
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

  // ---- Menu tab: browse and edit the radio's menu (see where you are, step, enter, edit values, jump to an item) ----
  var ML={'1':'RADIO','2':'SSTV','3':'APRS','1-9':'AUX','2-5':'RSV','2-7':'SUPERIMPOSE','2-8':'TX MODE','2-9':'VC SHUTTER','1-1':'DISPLAY','1-1-1':'POWER-ON MSG','1-1-2':'CONTRAST','1-2':'AUDIO','1-2-1':'BEEP VOLUME','1-2-3':'SPEAKER','1-2-4':'VOICE','1-2-5':'VOICE VOLUME',
'1-3':'RECEIVE','1-3-4':'FM/AM MODE','1-3-5':'AIP','1-4':'MEMORY','1-4-1':'AUTO PM STORE','1-4-3':'LOCKOUT','1-4-4':'MEMORY NAME','1-6':'TNC','1-7':'REPEATER','1-7-1':'OFFSET','1-7-2':'AUTO OFFSET','1-7-3':'1750 KEY','1-7-4':'TX HOLD',
'1-8':'MIC','1-8-1':'PF1','1-8-2':'PF2','1-8-3':'PF3','1-8-4':'PF4','1-9-1':'SCAN RESUME','1-9-2':'VISUAL SCAN','1-9-5':'COM SPEED','1-9-6':'DATA SPEED','1-9-7':'RESET',
'2-1':'MY CALL','2-2':'MY CALL COLOR','2-3':'MESSAGE','2-4':'MESSAGE COLOR','2-6':'RSV COLOR',
'3-1':'MY CALLSIGN','3-4':'MY POSITION','3-6':'POSITION COMMENT','3-8':'STATION ICON','3-9':'STATUS TEXT','3-B':'PACKET PATH','3-C':'BEACON TX','3-D':'BEACON INTERVAL','3-E':'UNPROTOCOL','3-J':'PACKET SPEED','3-K':'DIGIPEATER','3-L':'UIDIGI','3-M':'AUTO MSG REPLY','3-N':'REPLY MSG','3-O':'BLN GROUP','3-P':'MSG GROUP'};
  function mkey(a) { var g = a[1], i = a[2], sb = a[3], lv = a[4]; return g === '1' ? (lv === '0' ? '1' : ('1-' + i + (lv === '1' ? '' : '-' + sb))) : (lv === '0' ? g : g + '-' + sb); }
  function crumbs(a) {
    var g = a[1], i = a[2], sb = a[3], lv = a[4], out = [];
    function nm(k) { return ML[k] ? ML[k] : k; }
    out.push(nm(g));
    if (g === '1') { if (lv !== '0') out.push(nm('1-' + i)); if (lv === '2' || lv === '3') out.push(nm('1-' + i + '-' + sb)); }
    else if (lv === '2' || lv === '3') out.push(nm(g + '-' + sb));
    return out;
  }
  var mpg = document.createElement('div');
  mpg.className = 'page'; mpg.id = 'menu'; mpg.style.cssText = 'grid-template-columns:1fr 360px;gap:14px;align-content:start';
  var jumpOpts = Object.keys(ML).filter(function (k) { return /^1-\d-\d$/.test(k) || /^[23]-[0-9A-Z]$/.test(k); }).sort().map(function (k) { return '<option value="' + k + '">' + k + ' · ' + ML[k] + '</option>'; }).join('');
  mpg.innerHTML = '<div class=card><h3>RADIO MENU <em id="mn-state"></em></h3>' +
    '<div id="mn-path" style="font-size:13px;color:#8892a2;min-height:18px"></div>' +
    '<div id="mn-val" style="font-size:30px;font-weight:300;margin:10px 0 4px;min-height:42px;font-variant-numeric:tabular-nums"></div><div id="mn-addr" style="font-size:12px;color:#8892a2;margin-bottom:14px"></div>' +
    '<div id="mn-btns"></div><div class=note id="mn-msg" style="margin-top:12px"></div></div>' +
    '<div style="display:grid;gap:14px;align-content:start"><div class=card><h3>JUMP TO AN ITEM</h3><select id="mn-jump" style="width:100%;background:#0b0e12;color:#e6e9ef;border:1px solid #2a3039;border-radius:7px;padding:7px">' + jumpOpts + '</select><div style="margin-top:10px"><button data-m="jump" style="' + btnCss + '">open it</button></div></div>' +
    '<div class=card><h3>MORE</h3><div class=note style="line-height:1.7">Typing text into items (power-on message, call signs), reading every setting into a backup and restoring it are on the engineering page.<div style="margin-top:10px"><a href="/head" style="color:#6aa6ff">open the engineering page</a></div></div></div></div>';
  var footEl = document.querySelector('.foot'); footEl.parentNode.insertBefore(mpg, footEl);
  var mtab = document.createElement('div'); mtab.className = 'tab'; mtab.dataset.t = 'menu'; mtab.textContent = 'Menu';
  document.querySelector('.tabs').appendChild(mtab); pages.push('menu'); mtab.onclick = function () { show('menu'); };
  var menuWasOpen = false;
  function mb(a, t, hot) { return '<button data-m="' + a + '" style="' + btnCss + (hot ? ';background:#2f5fb3;color:#fff' : '') + '">' + t + '</button>'; }
  function drawMenu(s) {
    var open = f(s, '2') === '2', b = f(s, 'b'), c = f(s, 'c');
    if (open && !menuWasOpen) show('menu'); menuWasOpen = open;
    var st = document.getElementById('mn-state'), pa = document.getElementById('mn-path'), va = document.getElementById('mn-val'), ad = document.getElementById('mn-addr'), bt = document.getElementById('mn-btns');
    if (!open || b.length < 5) { st.textContent = 'closed'; pa.textContent = 'The menu is closed.'; va.textContent = ''; ad.textContent = ''; bt.innerHTML = mb('open', 'open the menu', true); return; }
    var lv = b[4], g = b[1], text = c.indexOf('\u0006') >= 0;
    st.textContent = lv === '3' ? 'editing a value' : (lv === '2' ? 'item' : (lv === '1' ? 'sub-groups' : 'groups'));
    pa.textContent = crumbs(b).join('  ›  ');
    ad.textContent = 'menu ' + mkey(b);
    if (lv === '0') va.textContent = crumbs(b)[0] + ' menu';
    else if (lv === '1') va.textContent = (crumbs(b)[1] || '');
    else va.textContent = text ? '(text item: edit it on the engineering page)' : (c.slice(3).trim() || '—');
    var nav = mb('prev', '◀ previous') + mb('next', 'next ▶');
    if (lv === '3') bt.innerHTML = nav + mb('store', 'store (OK)', true) + mb('cancel', 'cancel (ESC)') + mb('close', 'close menu');
    else if (lv === '2') bt.innerHTML = nav + mb('edit', 'change value (OK)', true) + mb('close', 'close menu');
    else bt.innerHTML = nav + mb('enter', 'enter (OK)', true) + mb('close', 'close menu');
  }
  async function menuJump(target) {
    var m = document.getElementById('mn-msg'), p = target.split('-'), g = p[0];
    function adr(x) { return f(x, 'b'); }
    var s = await cur();
    for (var i = 0; i < 4 && f(s, '2') === '2'; i++) { await post('/key/esc'); s = (await until(function (x) { return f(x, '2') !== '2'; }, 2500)) || await cur(); }
    await post('/key/menu'); s = await until(function (x) { return f(x, '2') === '2' && f(x, 'b'); }); if (!s) { m.textContent = 'the menu did not open'; return; }
    async function step() { var before = adr(s); await post('/tune/1'); return (await until(function (x) { return adr(x) !== before; }, 2500)) || await cur(); }
    var n = 0; while (!(adr(s)[1] === g && adr(s)[4] === '0') && n++ < 8) s = await step();
    if (adr(s)[1] !== g) { m.textContent = 'group not found'; return; }
    await post('/key/ok'); s = await until(function (x) { return adr(x) !== ('0' + g + '00000') && adr(x)[4] !== '0'; }); if (!s) { m.textContent = 'stuck at the group'; return; }
    if (g === '1') {
      n = 0; while (!(adr(s)[2] === p[1] && adr(s)[4] === '1') && n++ < 12) s = await step();
      await post('/key/ok'); s = await until(function (x) { return adr(x)[4] === '2'; }); if (!s) { m.textContent = 'stuck at the sub-group'; return; }
      n = 0; while (adr(s)[3] !== p[2] && n++ < 12) s = await step();
    } else { n = 0; while (adr(s)[3] !== p[1] && n++ < 30) s = await step(); }
    m.textContent = '';
  }
  mpg.addEventListener('click', async function (e) {
    var a = e.target.dataset && e.target.dataset.m; if (!a) return;
    if (a === 'prev') await post('/tune/-1'); else if (a === 'next') await post('/tune/1');
    else if (a === 'open' || a === 'close') await post('/key/menu');
    else if (a === 'enter' || a === 'edit' || a === 'store') await post('/key/ok');
    else if (a === 'cancel') await post('/key/esc');
    else if (a === 'jump') { e.target.disabled = true; document.getElementById('mn-msg').textContent = 'going there…'; try { await menuJump(document.getElementById('mn-jump').value); } catch (x) { } e.target.disabled = false; }
  });
  setInterval(function () { cur().then(function (s) { drawAprs(s); drawScan(s); drawChips(s); drawMenu(s); }).catch(function () { }); }, 700);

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
    '<div style="display:flex;gap:6px;align-items:center;flex-wrap:wrap"><span style="font-size:11px;letter-spacing:.12em;color:#8892a2">KEYS</span>' + CB('k-single_a', 'single band A') + CB('k-single_b', 'single band B') + CB('k-scan_start', 'scan') + CB('k-scan_stop', 'stop scan') + CB('k-f', 'F') + CB('k-f_long', 'F (1 s)') + CB('k-pm', 'PM') + CB('k-menu', 'MNU') + CB('k-ok', 'OK') + CB('k-esc', 'ESC') + CB('k-bcon', 'BCON (sends a beacon)') + '</div>' +
    '<div style="display:flex;gap:18px;align-items:center;flex-wrap:wrap">' + SL('c-sqa', 'Squelch A', 31, 16) + SL('c-sqb', 'Squelch B', 31, 16) + SL('c-v1', 'Volume A', 24, 0) + SL('c-v3', 'Volume B', 24, 0) + '</div>';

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
    else if (a === 'k-bcon') { await post('/key/f_long'); await sleep(800); await post('/key/low'); }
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
