(function () {
  // Header is live from the panel link; the tabs below are still mock-up data.
  var bands = document.querySelectorAll('.strip .bd');
  var demo = document.querySelector('.demo');
  var app = document.querySelector('.app small');
  if (app) app.textContent = 'Companion · live header';
  var bar = document.createElement('div');
  bar.style.cssText = 'display:flex;gap:8px;align-items:center;margin-left:auto;padding-bottom:6px;font-size:12px;color:#8892a2';
  bar.innerHTML = '<span>Panel link keys:</span>' +
    [['call','CALL'],['band','A/B'],['func','F'],['scan_start','Scan band B'],['scan_stop','Stop scan']]
      .map(function (k) { return '<button data-k="' + k[0] + '" style="padding:5px 12px;border-radius:7px;border:0;background:#252b35;color:#c3cde0;cursor:pointer">' + k[1] + '</button>'; }).join('') +
    '<span id="lv-msg" style="min-width:90px"></span>';
  document.querySelector('.tabs').appendChild(bar);
  bar.addEventListener('click', function (e) {
    var k = e.target.getAttribute && e.target.getAttribute('data-k');
    if (!k) return;
    fetch('/key/' + k, { method: 'POST', headers: { 'X-D700': '1' } })
      .then(function (r) { return r.text(); })
      .then(function (t) { document.getElementById('lv-msg').textContent = k + ': ' + t; });
  });
  var ft = document.querySelectorAll('.foot span');
  if (ft[0]) ft[0].textContent = 'Header and key buttons are live from the panel jack. Everything below is demo data.';
  if (ft[2]) ft[2].textContent = 'Link: panel jack, 57600 8N1, 5 V logic';
  function mhz(hz) { return hz == null ? '—' : (hz / 1e6).toFixed(3); }
  function pill(t, cls) { return '<span class="b ' + (cls || '') + '">' + t + '</span>'; }
  function draw(i, hz, text, open, active) {
    var b = bands[i]; if (!b) return;
    b.querySelector('.f').innerHTML = mhz(hz) + '<small> MHz</small>';
    var d = b.querySelector('div');
    d.innerHTML = pill(text ? text : 'VFO?', 'on') + pill(open == null ? 'SQL ?' : (open ? 'SQL OPEN' : 'SQL CLOSED'), open ? 'g' : '') +
      (active === i + 1 ? pill('ACTIVE', 'y') : '');
  }
  function poll() {
    fetch('/state').then(function (r) { return r.json(); }).then(function (s) {
      draw(0, s.freq_a_hz, s.text_a, s.squelch_open_a, s.active_band);
      draw(1, s.freq_b_hz, s.text_b, s.squelch_open_b, s.active_band);
      if (demo) {
        demo.textContent = 'LIVE · PANEL LINK' + (s.scanning ? ' · SCANNING' : '') + (s.function ? ' · F' : '');
        demo.style.cssText = 'background:#1f3b2b;color:#6fe3a0';
      }
    }).catch(function () {
      if (demo) { demo.textContent = 'LINK LOST'; demo.style.cssText = 'background:#3a1212;color:#ff8a8a'; }
    });
  }
  poll(); setInterval(poll, 500);
})();
