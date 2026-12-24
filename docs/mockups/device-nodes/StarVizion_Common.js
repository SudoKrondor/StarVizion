/* Shared by the start screen and the three editor mockups: the app's theme, and number boxes that can be dragged. */
(function () {
  'use strict';
  /* ---------- themes ---------- */
  // Every page takes its interface colours from these. The colours of the user's own drawings never change with the theme.
  var DARK = {scheme:'dark',canvas:'#141414',grid:'#2b2b2b',node:'#1b1b1b',panel:'#1b1b1b',panel2:'#202020',tabon:'#333333',edge:'#3c3c3c',line:'#2e2e2e',row:'#252525',text:'#b4b4b4',strong:'#ffffff',soft:'#d8d8d8',weak:'#7a7a7a',
    btn:'#3c3c3c',btnhi:'#4a4a4a',hover:'#292929',sel:'#005c80',selrim:'#2a8fbf',onsel:'#ffffff',pick:'#0d2c3a',edit:'#0a0a0a',rim:'#5a5a5a',knob:'#9a9a9a',only:'#e09a3a',hot:'#7cc4ff',bad:'#ff6b6b',ok:'#7fd39a',live:'#4cc36e',
    'new':'#7cc4ff',chip:'#2c2c2c',recipe:'#0f1c24','c-str':'#ff9fce','c-bool':'#ffcf70','c-fn':'#dcdcaa','c-num':'#b5cea8','c-row':'#8fe3a4','c-out':'#f2c14e','c-old':'#ffb86b',shade:'rgba(0,0,0,.5)'};
  function mix(a, b) { var o = {}, k; for (k in a) o[k] = a[k]; for (k in b) o[k] = b[k]; return o; }
  var THEMES = {
    dark: {label:'Dark', note:'The usual look.', v:DARK, tc:{}, fill:.32},
    light: {label:'Light', note:'Dark text on a light window.', fill:.9,
      v:mix(DARK,{scheme:'light',canvas:'#eceef0',grid:'#cfd3d7',node:'#ffffff',panel:'#f8f8f8',panel2:'#f1f1f1',tabon:'#dcdfe2',edge:'#c9c9c9',line:'#dedede',row:'#eff1f3',text:'#3c3c3c',strong:'#151515',soft:'#2a2a2a',weak:'#6a6a6a',
        btn:'#e2e4e6',btnhi:'#d2d5d8',hover:'#e6e8ea',sel:'#90d1ff',selrim:'#3a9be0',onsel:'#0a3f78',pick:'#d8edfb',edit:'#ffffff',rim:'#a4a4a4',knob:'#7c7c7c',only:'#9a5a00',hot:'#1f7fd0',bad:'#c62828',ok:'#1f7a3d',live:'#1f8a3f',
        'new':'#1668c7',chip:'#eceef0',recipe:'#e4f1fa','c-str':'#b0276c','c-bool':'#8a5a00','c-fn':'#6b5d00','c-num':'#2f6b2a','c-row':'#1f7a3d','c-out':'#8a6400','c-old':'#9a4d00',shade:'rgba(0,0,0,.18)'}),
      tc:{num:'#1668c7',bool:'#a86200',txt:'#c2347f',col:'#c24a33',eng:'#23803d',draw:'#7440d0',layer:'#8f6c00',glia:'#127d73',kin:'#9238c4',plug:'#bb520a'}},
    colourblind: {label:'Colour-blind friendly', note:'Colours that stay apart, and every kind of wire has its own line pattern.', fill:.32,
      v:mix(DARK,{weak:'#8c8c8c',only:'#e69f00',bad:'#ff9147',ok:'#7cc8f5',live:'#7cc8f5','c-row':'#7cc8f5','c-num':'#cfe3f5'}),
      tc:{num:'#56b4e9',bool:'#e69f00',txt:'#e08fbd',col:'#e8702a',eng:'#00b384',draw:'#f0e442',layer:'#ffffff',glia:'#9fe0d0',kin:'#9d8cff',plug:'#c08a5a'},
      dash:{num:'7 6',bool:'2 4.5',txt:'8 2 1 2',col:'10 3',eng:'',draw:'13 3 2 3',layer:'1 5',glia:'3 5',kin:'14 6',plug:'4 2.5'}},
    contrast: {label:'High contrast', note:'Black and white with bright edges, and patterned wires.', fill:.2,
      v:mix(DARK,{canvas:'#000000',grid:'#3a3a3a',node:'#000000',panel:'#000000',panel2:'#000000',tabon:'#3a3a3a',edge:'#d0d0d0',line:'#8a8a8a',row:'#161616',text:'#ffffff',soft:'#ffffff',weak:'#d6d6d6',btn:'#2e2e2e',btnhi:'#555555',hover:'#303030',
        sel:'#ffe100',selrim:'#ffe100',onsel:'#000000',pick:'#3a3500',edit:'#000000',rim:'#ffffff',knob:'#ffffff',only:'#ffc14d',hot:'#5cd6ff',bad:'#ff8a8a',ok:'#7dffa0',live:'#7dffa0',chip:'#1c1c1c',recipe:'#000000'}),
      tc:{num:'#5cb8ff',bool:'#ffc21a',txt:'#ff9ccf',col:'#ff9a7a',eng:'#5cff85',draw:'#c9a6ff',layer:'#ffe066',glia:'#4dfff0',kin:'#e3b3ff',plug:'#ffab66'}}
  };
  THEMES.contrast.dash = THEMES.colourblind.dash;
  var ORDER = ['dark','light','colourblind','contrast'], KEY = 'svTheme', now = 'dark', sets = [], after = [];
  var css = ORDER.map(function (n) { var v = THEMES[n].v, t = mix(TC0(), THEMES[n].tc), k, s = 'html[data-theme=' + n + ']{color-scheme:' + v.scheme + ';';
    for (k in v) if (k !== 'scheme') s += '--' + k + ':' + v[k] + ';'; for (k in t) s += '--' + k + ':' + t[k] + ';'; return s + '}'; });
  function TC0() { return {num:'#3d9bff',bool:'#ffb31a',txt:'#ff6fb5',col:'#ff7f6b',eng:'#4fc56b',draw:'#a86bff',layer:'#f2c14e',glia:'#2ec4b6',kin:'#c77dff',plug:'#ff8a3d'}; }
  css.push(
    'html[data-theme=light] .card>b[style]{color:var(--weak)!important}',
    'html[data-theme=light] .tile svg,html[data-theme=light] .shapechip svg{filter:invert(.85)}html[data-theme=light] .tile .ic svg{filter:none}',
    // told apart by colour only elsewhere: add a sign or a line
    'html[data-theme=colourblind] :is(.res.bad,.mres.bad,.lr.bad,.now.bad)::before,html[data-theme=contrast] :is(.res.bad,.mres.bad,.lr.bad,.now.bad)::before{content:"\\26A0\\00A0"}',
    'html[data-theme=colourblind] .prow.bad,html[data-theme=contrast] .prow.bad{outline-style:dashed}',
    'html[data-theme=contrast] :is(.ebtn,.hbtn,.tb,.stb,.dtab,.lb-chip,.ibtn,.vtab,.tile,.lb-card,#v-library .card){outline:1px solid var(--line);outline-offset:-1px}html[data-theme=contrast] #v-library .card.sel{outline:3px solid var(--sel)}',
    'html[data-still] .wire-ants{animation:none!important}',
      // an editor page as a tab of the graph editor (Alan 2026-12-23): no title line; the graph editor says where its own top bar and left pane stand
    'html[data-tab] header{display:none!important}html[data-tab] body{background:transparent}html[data-tab] #app{height:100vh}html[data-tab] #app>*{margin-top:var(--mt,70px);background-color:var(--panel)}html[data-tab] #app>#canvas{background-color:var(--canvas)}html[data-tab] #app>:first-child{margin-top:var(--lt,34px);width:var(--lw,264px)}',
    // number boxes
    'input.sv-num{padding-right:14px!important;cursor:ew-resize;background-image:url("data:image/svg+xml,%3Csvg xmlns=\'http://www.w3.org/2000/svg\' width=\'9\' height=\'14\'%3E%3Cpath d=\'M1.5 5.5L4.5 2l3 3.5zM1.5 8.5l3 3.5 3-3.5z\' fill=\'%23909090\'/%3E%3C/svg%3E")!important;background-repeat:no-repeat!important;background-position:right 2px center!important}',
    'input.sv-num:focus{cursor:text}html.sv-scrub,html.sv-scrub *{cursor:ew-resize!important}');
  var st = document.createElement('style'); st.textContent = css.join('\n'); document.head.appendChild(st);
  function paint(name) {
    now = THEMES[name] ? name : 'dark'; document.documentElement.setAttribute('data-theme', now);
    sets.forEach(function (o) { for (var k in o.base) o.tc[k] = THEMES[now].tc[k] || o.base[k]; });
  }
  function tellFrames(w) { [].forEach.call(document.querySelectorAll('iframe'), function (f) { if (f.contentWindow && (!w || w === f.contentWindow)) f.contentWindow.postMessage({sv:'theme', name:now, still:still}, '*'); }); }
  // moving dashes on the Signal wires: on, unless switched off in Settings
  var still = false; function setStill(v) { still = !!v; document.documentElement.toggleAttribute('data-still', still); }
  function change(name) { if (name === now) return; paint(name); after.forEach(function (f) { f(now); }); tellFrames(); }
  var UI = window.SV_UI = {
    themes: ORDER.map(function (n) { return {id:n, label:THEMES[n].label, note:THEMES[n].note, v:THEMES[n].v, tc:mix(TC0(), THEMES[n].tc), dash:THEMES[n].dash}; }),
    theme: function () { return now; },
    moving: function (on) { if (on !== undefined) { try { localStorage.setItem('svStill', on ? '' : '1'); } catch (e) {} setStill(!on); tellFrames(); } return !still; },
    set: function (n) { try { localStorage.setItem(KEY, n); } catch (e) {} change(n); },
    colours: function (base) { var o = {base:base, tc:mix(base, {})}; sets.push(o); paint(now); return o.tc; }, // a page's kind colours; they follow the theme
    fill: function () { return THEMES[now].fill; },
    dash: function (kind) { var d = THEMES[now].dash; return d ? d[kind] || '' : null; }, // null = this theme has no patterns
    changed: function (f) { after.push(f); },
    /* Fit or Pixels (Alan 2026-12-23): in Fit 1 is the edge, and a number box shows it as 100%. half = centre to edge in pixels.
       Switching converts a plain number, so the drawing stays where it is; any other formula stays as typed */
    conv: function (n, half, to) { return to === 'pixels' ? +(n * half).toFixed(2) : +(n / half).toFixed(4); },
    swap: function (x, half, to) { return /^\s*-?(\d+\.?\d*|\.\d+)\s*$/.test(x) ? String(this.conv(+x, half, to)) : String(x); },
    swapIn: function (text, f, half, to) { var me = this; return String(text).replace(new RegExp('^(' + f + ' = )(.*)$', 'gm'), function (m, a, x) { return a + me.swap(x, half, to); }); },
    lines: function (text, width, measure) { // a text's lines: its own line breaks, and wrapped at width; measure(words) gives their width
      var out = []; String(text).split('\n').forEach(function (l) { var cur = '';
        l.split(/(?<= )/).forEach(function (w) { if (cur && measure((cur + w).trimEnd()) > width) { out.push(cur.trimEnd()); cur = ''; }
          while (w.length > 1 && measure(w.trimEnd()) > width) { var n = w.length - 1; while (n > 1 && measure(w.slice(0, n)) > width) n--; out.push(w.slice(0, n)); w = w.slice(n); } cur += w; });
        out.push(cur.trimEnd()); }); return out; }
  };
  UI.tab = parent !== window && /[?&]tab\b/.test(location.search); if (UI.tab) document.documentElement.setAttribute('data-tab', '');
  var saved = null; try { saved = localStorage.getItem(KEY); } catch (e) {}
  paint(saved); try { setStill(localStorage.getItem('svStill')); } catch (e) {}
  window.addEventListener('message', function (e) { var m = e.data; if (!m) return;
    if (m.sv === 'theme' && e.source === parent && parent !== window) { setStill(m.still); change(m.name); tellFrames(); }
    if (m.sv === 'theme?') tellFrames(e.source);
    if (m.sv === 'size' && UI.tab && e.source === parent) { ['lw', 'lt', 'mt'].forEach(function (k) { document.documentElement.style.setProperty('--' + k, m[k] + 'px'); }); window.dispatchEvent(new Event('resize')); } });
  window.addEventListener('storage', function (e) { if (e.key === KEY && e.newValue) change(e.newValue); if (e.key === 'svStill') setStill(e.newValue); });
  if (parent !== window) parent.postMessage({sv:'theme?'}, '*');

  /* ---------- number boxes: drag left or right, click the arrows, or type ---------- */
  var BOX = 'input.gnum,input.enum,input.te.num,input[data-n],input[data-sec],input[data-vz],input[data-pt],input[data-t=num]', ATTR = ['data-g','data-k','data-n','data-sec','data-vz','data-pt','data-f'];
  var FRACTION = /^(ScaleX|ScaleY|PivotX|PivotY|Opacity|\w*alpha|\w*Alpha|TintAmount|GradientAmount|PulseAmount|PulseSpeed|Flicker|WaveSpeed|FadeIn|SlideIn|Wobble|WidthToHeightRatio|TopPointPosition)$/;
  var UNIT = /^(Opacity|\w*[aA]lpha|TintAmount|GradientAmount|PulseAmount|Flicker)$/, WHOLE = /^(Sides|PointCount|Count|Columns|Rows|Subdivisions|Rings|Spokes|Petals|Steps)$/;
  var FROM0 = /(Width|Height|Radius|Thickness|Length|Size|Blur|Speed|Time|Gap|Glow|EdgeFade|Outline|outline|Spacing|Amount|Subdivisions|Shaft)$|^(Typewriter|FadeIn|SlideIn|Wave|Shake|ScrollLong)$/, SIGNED = /^(BendAmount)$/;
  var isNum = function (s) { return /^\s*-?(\d+\.?\d*|\.\d+)\s*$/.test(s); };
  var boxOf = function (t) { return t && t.matches && t.matches(BOX) && !t.disabled && isNum(t.value) ? t : null; };
  function nameOf(el) { for (var i = 0; i < ATTR.length; i++) if (el.hasAttribute(ATTR[i])) return el.getAttribute(ATTR[i]).split('.').pop(); return ''; }
  function rule(el) { var n = nameOf(el), r = {step:FRACTION.test(n) ? .05 : 1, min:-Infinity, max:Infinity, whole:false};
    if (FROM0.test(n) && !SIGNED.test(n)) r.min = 0; if (UNIT.test(n)) { r.min = 0; r.max = 1; }
    if (WHOLE.test(n)) { r.whole = true; r.min = n === 'Sides' || n === 'PointCount' || n === 'Steps' ? 3 : n === 'Subdivisions' ? 0 : 1; }
    if (el.hasAttribute('data-sec')) { r.whole = true; r.min = 1; r.max = 600; } if (el.hasAttribute('data-vz')) { r.min = 40; r.max = 4000; } if (n === 'w' || n === 'h') r.min = 1;
    return r; }
  // A change redraws the page and with it the box, so the box is found again by what it holds.
  function handle(el) { var a = ATTR.filter(function (k) { return el.hasAttribute(k); }).map(function (k) { return '[' + k + '="' + CSS.escape(el.getAttribute(k)) + '"]'; }).join(''), own = el.closest('.node[id],#pane'), sel = (own ? '#' + CSS.escape(own.id) + ' ' : '') + 'input' + a, i = [].indexOf.call(document.querySelectorAll(sel), el);
    return function () { return el.isConnected ? el : (el = document.querySelectorAll(sel)[i] || el); }; }
  function put(get, v, r) { var el = get(), s = String(+Math.min(r.max, Math.max(r.min, r.whole ? Math.round(v) : v)).toFixed(4)); if (el.value === s) return;
    var typing = document.activeElement === el; el.value = s; el.dispatchEvent(new Event('change', {bubbles:true})); if (typing && document.activeElement !== get()) get().focus(); }
  var fine = function (e) { return e.shiftKey ? 10 : e.altKey ? .1 : 1; };
  var onArrow = function (el, e) { var b = el.getBoundingClientRect(); return e.clientX > b.right - 14 * (b.width / el.offsetWidth || 1) ? (e.clientY < b.top + b.height / 2 ? 1 : -1) : 0; };
  document.addEventListener('mousedown', function (e) {
    var el = boxOf(e.target); if (!el || e.button) return;
    var arrow = onArrow(el, e), typing = document.activeElement === el; if (typing && !arrow) return; // being typed in: the mouse picks text
    e.preventDefault();
    var get = handle(el), old = document.activeElement; if (old && old !== el && old.matches('input,textarea')) old.blur(); // what was typed elsewhere counts first
    el = get(); var r = rule(el), v = +el.value, x0 = e.clientX, moved = false, wait, again, frame = 0, next;
    var step = function () { v = +get().value; put(get, v + arrow * r.step * (r.whole && e.altKey ? 1 : fine(e)), r); };
    if (arrow) { step(); wait = setTimeout(function () { again = setInterval(step, 70); }, 400); }
    var move = function (m) { if (arrow) return; if (!moved) { if (Math.abs(m.clientX - x0) < 4) return; moved = true; x0 = m.clientX; document.documentElement.classList.add('sv-scrub'); return; }
      v = Math.min(r.max, Math.max(r.min, v + (m.clientX - x0) / 2 * r.step * fine(m))); x0 = m.clientX; next = Math.round(v / (r.step * (m.altKey ? .1 : 1))) * r.step * (m.altKey ? .1 : 1);
      if (!frame) frame = requestAnimationFrame(function () { frame = 0; put(get, next, r); }); };
    var up = function () { clearTimeout(wait); clearInterval(again); removeEventListener('mousemove', move, true); removeEventListener('mouseup', up, true); removeEventListener('blur', up); document.documentElement.classList.remove('sv-scrub');
      if (frame) { cancelAnimationFrame(frame); put(get, next, r); } if (!arrow && !moved) { get().focus(); get().select(); } };
    addEventListener('mousemove', move, true); addEventListener('mouseup', up, true); addEventListener('blur', up);
  }, true);
  document.addEventListener('keydown', function (e) { var el = boxOf(e.target); if (!el || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return; e.preventDefault(); var r = rule(el); put(handle(el), +el.value + (e.key === 'ArrowUp' ? 1 : -1) * r.step * fine(e), r); }, true);
  document.addEventListener('mousemove', function (e) { var el = boxOf(e.target); if (el && el.classList.contains('sv-num')) el.style.cursor = onArrow(el, e) ? 'default' : ''; });
  // A box that holds a formula (ƒ) or text is not marked, so it can't be dragged; typing still changes it.
  function mark(root) { [].forEach.call(root.querySelectorAll ? root.querySelectorAll(BOX) : [], one); if (root.matches && root.matches(BOX)) one(root); }
  function one(el) { var on = isNum(el.value); el.classList.toggle('sv-num', on); if (on && !el.title) el.title = 'Drag left or right, use the arrows, or click and type. Shift = bigger steps, Alt = finer.'; }
  document.addEventListener('input', function (e) { if (e.target.matches && e.target.matches(BOX)) one(e.target); });
  new MutationObserver(function (l) { l.forEach(function (m) { [].forEach.call(m.addedNodes, function (n) { if (n.nodeType === 1) mark(n); }); }); }).observe(document.documentElement, {childList:true, subtree:true});
})();
