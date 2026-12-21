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
  poll(); setInterval(poll, 500);
})();
