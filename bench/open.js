// Presses Play and says what became of the page. (Plain enough for an old browser.)
(function () {
  var errs = [], tag = (location.hash || '').slice(1), t0 = Date.now();
  if (!tag) return;
  addEventListener('error', function (e) { errs.push(String(e.message)); });
  addEventListener('unhandledrejection', function (e) { errs.push(String(e.reason)); });
  function say(what) {
    var b = document.body.dataset, x = new XMLHttpRequest();
    x.open('POST', '/r'); x.send(JSON.stringify({ tag: tag, what: what, ms: Date.now() - t0, game: b.game || '', why: b.why || '', say: document.getElementById('say').textContent, play: !document.getElementById('play').hidden, gpu: !!navigator.gpu, errs: errs.slice(0, 4), ua: navigator.userAgent.replace(/.*(Firefox|Chrome)/, '$1') }));
  }
  setTimeout(function () { var p = document.getElementById('play'); if (p.hidden) { say('no play'); return; } p.click(); }, 1500);
  var n = 0, seen = 0, i = setInterval(function () {
    n++; var g = document.body.dataset.game;
    if (g === 'playing') { if (++seen >= 6) { clearInterval(i); say('done'); } }
    else if (g === 'failed' || g === 'ended') { clearInterval(i); say('done'); }
    else if (n > 60) { clearInterval(i); say('timed out'); }
  }, 1000);
})();
