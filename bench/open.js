// Presses Play and says what became of the page. (Plain enough for an old browser.)
(function () {
  var errs = [], tag = (location.hash || '').slice(1), t0 = Date.now();
  if (!tag) return;
  var raf = window.requestAnimationFrame.bind(window), want = null;
  window.requestAnimationFrame = function (f) { return raf(function (t) { try { return f(t); } finally {
    if (want) { var w = want, c = document.createElement('canvas'), g = document.getElementById('game'); want = null; c.width = 480; c.height = 270;
      try { c.getContext('2d').drawImage(g, 0, 0, 480, 270); w(c.toDataURL('image/jpeg', 0.8)); } catch (e) { errs.push('picture: ' + e); w(''); } } } }); };
  addEventListener('error', function (e) { errs.push(String(e.message)); });
  addEventListener('unhandledrejection', function (e) { errs.push(String(e.reason)); });
  function say(what) {
    if (what === 'done' && document.body.dataset.game === 'playing') { want = function (img) { send(what, img); }; setTimeout(function () { if (want) { want = null; send(what, ''); } }, 3000); } else send(what, '');
  }
  function send(what, img) {
    var b = document.body.dataset, x = new XMLHttpRequest();
    x.open('POST', '/r'); x.send(JSON.stringify({ tag: tag, what: what, img: img, wasm: typeof WebAssembly, ms: Date.now() - t0, game: b.game || '', why: b.why || '', say: document.getElementById('say').textContent, play: !document.getElementById('play').hidden, gpu: !!navigator.gpu, errs: errs.slice(0, 4), ua: navigator.userAgent.replace(/.*(Firefox|Chrome)/, '$1') }));
  }
  setTimeout(function () { var p = document.getElementById('play'); if (p.hidden) { say('no play'); return; } p.click(); }, 1500);
  var n = 0, seen = 0, i = setInterval(function () {
    n++; var g = document.body.dataset.game;
    if (g === 'playing') { if (++seen >= 6) { clearInterval(i); say('done'); } }
    else if (g === 'failed' || g === 'ended') { clearInterval(i); say('done'); }
    else if (n > 60) { clearInterval(i); say('timed out'); }
  }, 1000);
})();
