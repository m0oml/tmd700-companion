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
  document.querySelector('.tabs').appendChild(bar);
  bar.addEventListener('click', function (e) {
    var k = e.target.getAttribute && e.target.getAttribute('data-k');
    if (!k) return;
    fetch(k.indexOf('t:') === 0 ? '/tune/' + k.slice(2) : '/key/' + k, { method: 'POST', headers: { 'X-D700': '1' } })
      .then(function (r) { return r.text(); })
      .then(function (t) { document.getElementById('lv-msg').textContent = k + ': ' + t; });
  });
  var ft = document.querySelectorAll('.foot span');
  if (ft[0]) ft[0].textContent = 'Header and key buttons are live from the panel jack. Everything below is demo data.';
  if (ft[2]) ft[2].textContent = 'Link: panel jack, 57600 8N1, 5 V logic';
  function mhz(hz) { return hz == null ? '—' : (hz / 1e6).toFixed(3); }
  function pill(t, cls) { return '<span class="b ' + (cls || '') + '">' + t + '</span>'; }
  function draw(i, hz, text, open, ctrl, tx, xmit) {
    var b = bands[i]; if (!b) return;
    b.querySelector('.f').innerHTML = mhz(hz) + '<small> MHz</small>';
    var d = b.querySelector('div');
    d.innerHTML = pill(text ? text : 'VFO?', 'on') + pill(open == null ? 'SQL ?' : (open ? 'SQL OPEN' : 'SQL CLOSED'), open ? 'g' : '') +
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
  poll(); setInterval(poll, 500);
})();
