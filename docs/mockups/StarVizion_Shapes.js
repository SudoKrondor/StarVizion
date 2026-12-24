/* StarVizion mockups: every shape an Engram can draw, for the Engram editor, the graph editor and the Synapse editor.
   SV_SHAPES.size = the Vizlet's size a page draws in: a shape's formulas may use VizletWidth and VizletHeight. */
window.SV_SHAPES=(()=>{
const esc=s=>String(s).replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/"/g,'&quot;');
const R=d=>d*Math.PI/180, f2=n=>+(+n).toFixed(2), size=()=>api.size();
/* ---------- shapes and their settings (from crates/model/src/preset.rs) ---------- */
const KIND={Ellipse:'Formula',Rectangle:'Formula',Triangle:'Formula',Polygon:'Formula',Trapezoid:'Formula',Star:'Formula',Line:'Points',Path:'Points',Arc:'Formula',Cross:'Formula',Arrow:'Formula',Crosshair:'Formula',TickMarks:'Formula',BracketCorners:'Formula',Heart:'Formula',Text:'Text',Grid:'Grid',Custom:'Formula (typed)'};
const OWN={
  Ellipse:{Width:20,Height:20},
  Rectangle:{Width:40,Height:40,RoundedCorners:false,CornerRadius:6},
  Triangle:{Width:40,Height:40,TopPointPosition:0},
  Polygon:{Sides:6,Width:40,Height:40,StartAngle:270,CornerRadius:0},
  Trapezoid:{BottomWidth:60,TopWidth:30,Height:30,TopOffset:0},
  Star:{PointCount:5,OuterRadius:20,InnerRadius:8,StartAngle:270},
  Line:{Thickness:2,BendAmount:0,Dashed:false,DashLength:6,GapLength:4},
  Path:{Thickness:2,Closed:false,Dashed:false,DashLength:6,GapLength:4},
  Arc:{Radius:20,StartAngle:0,Sweep:270,Thickness:4},
  Cross:{ArmLength:20,ArmThickness:4,Angle:0},
  Arrow:{Length:40,HeadWidth:16,HeadLength:12,Shaft:true,ShaftThickness:4},
  Crosshair:{ArmLength:12,Thickness:2,CentreGap:4,CentreDot:false},
  TickMarks:{Count:9,Radius:40,TickLength:6,Thickness:2,StartAngle:135,Sweep:270},
  BracketCorners:{Width:60,Height:40,CornerArmLength:10,Thickness:2},
  Heart:{Size:30,WidthToHeightRatio:1},
  Text:{FontSize:16,Bold:false,Italic:false},
  Grid:{Width:120,Height:120,Columns:6,Rows:6,CellWidth:20,CellHeight:20,Subdivisions:0,Rings:4,Spokes:8,StartAngle:270,Thickness:1,DotSize:2,Border:true,CentreLines:false},
  Custom:{Size:40,Wobble:0.25,Petals:6,Steps:240,Closed:true},
};
function gridShows(e){const size=['Width','Height'],cells=e.gridCells==='Size'?['CellWidth','CellHeight']:['Columns','Rows'];
  return {Lines:[...size,...cells,'Subdivisions','Thickness','Border','CentreLines'],Dots:[...size,...cells,'DotSize','Border'],
          Polar:[...size,'Rings','Spokes','StartAngle','Thickness','Border','CentreLines']}[e.grid];}
const LINE0=()=>({start:{x:-30,y:0},end:{x:30,y:0}}), PATH0=()=>[{x:-30,y:10},{x:0,y:-10},{x:30,y:10}];
const P=(name,shape,changes={},extra={})=>({name,shape,changes,...extra});
const GROUPS=[
 ['Shapes','15 in the app',[P('Ellipse','Ellipse'),P('Rectangle','Rectangle'),P('Triangle','Triangle'),P('Polygon','Polygon'),P('Trapezoid','Trapezoid'),P('Star','Star'),P('Line','Line'),P('Path','Path'),P('Arc','Arc'),P('Cross','Cross'),P('Arrow','Arrow'),P('Crosshair','Crosshair'),P('Tick marks','TickMarks'),P('Bracket corners','BracketCorners'),P('Heart','Heart')]],
 ['Familiar names','20 in the app: a shape with set values',[P('Circle','Ellipse'),P('Square','Rectangle'),P('Rounded rectangle','Rectangle',{Width:60,Height:30,RoundedCorners:true,CornerRadius:8}),P('Capsule','Rectangle',{Width:60,Height:20,RoundedCorners:true,CornerRadius:10}),P('Bar','Rectangle',{Width:100,Height:10}),
   P('Equal-sided triangle','Triangle',{Height:35}),P('Right triangle','Triangle',{TopPointPosition:-1}),P('Diamond','Polygon',{Sides:4,Width:30}),P('Hexagon','Polygon'),P('Parallelogram','Trapezoid',{BottomWidth:50,TopWidth:50,TopOffset:15}),
   P('Curve','Line',{BendAmount:20}),P('Dashed line','Line',{Dashed:true}),P('Polyline','Path'),P('Closed outline','Path',{Closed:true}),P('Half circle','Arc',{StartAngle:180,Sweep:180}),
   P('Ring','Arc',{Sweep:360}),P('Pie wedge','Arc',{StartAngle:270,Sweep:90,Thickness:20}),P('Arc band','Arc',{Sweep:120,Thickness:10}),P('X','Cross',{Angle:45}),P('Chevron','Arrow',{Shaft:false})]],
 ['Text, grid and formula','',[P('Text box','Text'),P('Text canvas','Text',{},{canvas:true}),P('Grid','Grid',{},{grid:'Lines',isNew:true}),P('Dot grid','Grid',{Columns:8,Rows:8},{grid:'Dots',isNew:true}),P('Polar grid','Grid',{},{grid:'Polar',isNew:true}),P('Radar','Grid',{Width:160,Height:100,Rings:3,Spokes:12,CentreLines:true},{grid:'Polar',isNew:true}),P('Custom formula','Custom'),P('Bitmap','Bitmap',{},{later:true})]],
];
const ALLP=GROUPS.flatMap(g=>g[2]);
const presetNamed=n=>ALLP.find(p=>p.name===n);

/* ---------- mockup StarCalc: lines of "name = expression", the last x and y draw the shape ---------- */
const FN={sin:Math.sin,cos:Math.cos,tan:Math.tan,abs:Math.abs,sqrt:Math.sqrt,min:Math.min,max:Math.max,floor:Math.floor,round:Math.round,pow:Math.pow,atan2:Math.atan2,exp:Math.exp,log:Math.log,
  asin:Math.asin,acos:Math.acos,atan:Math.atan,ceil:Math.ceil,sign:Math.sign,hypot:Math.hypot,mod:(a,b)=>((a%b)+b)%b,rad:d=>d*Math.PI/180,deg:r=>r*180/Math.PI,lerp:(a,b,u)=>a+(b-a)*u,clamp:(v,a,b)=>Math.min(b,Math.max(a,v)),
  walkx:(t,...p)=>walk(t,p)[0],walky:(t,...p)=>walk(t,p)[1]};
function walk(t,p){const n=p.length/2,f=((t%1)+1)%1*n,i=Math.floor(f),u=f-i,j=(i+1)%n;return [p[2*i]+(p[2*j]-p[2*i])*u,p[2*i+1]+(p[2*j+1]-p[2*i+1])*u];}
function compileCalc(src,names){ // throws "line N: ..." for the first problem
  const known=new Set([...Object.keys(FN),'pi','t',...names]),body=[];let hasX=false,hasY=false;
  src.split('\n').forEach((raw,k)=>{const line=raw.replace(/\/\/.*$/,'').trim();if(!line)return;
    const m=line.match(/^([A-Za-z_][A-Za-z0-9_]*)\s*=(?!=)\s*(.+)$/);if(!m)throw `line ${k+1}: write it as  name = something`;
    const [,name,expr]=m;if(/[^0-9a-zA-Z_+\-*/%().,\s^?:<>=!&|]/.test(expr))throw `line ${k+1}: a sign StarCalc doesn't know`;
    (expr.match(/[A-Za-z_][A-Za-z0-9_]*/g)||[]).forEach(w=>{if(!known.has(w))throw `line ${k+1}: "${w}" isn't a setting, a function or a name made above`;});
    if(Object.keys(FN).includes(name)||name==='pi'||name==='t')throw `line ${k+1}: ${name} is already a built-in name`;
    known.add(name);if(name==='x')hasX=true;if(name==='y')hasY=true;body.push(`${name}=(${expr.replace(/\^/g,'**')});`);});
  if(!hasX||!hasY)throw 'it needs an x = line and a y = line';
  const locals=[...known].filter(n=>!(n in FN)&&n!=='pi'&&n!=='t'&&!names.includes(n));
  let f;try{f=new Function('V','F','t',`const pi=Math.PI;const {${Object.keys(FN).join(',')}}=F;const {${names.join(',')||'_n'}}=V;let ${locals.join(',')};${body.join('')}return [x,y];`);}catch(err){throw 'the formula can\'t be read: check the brackets and signs ('+err.message+')';}
  return (V,t)=>f(V,FN,t);
}
const VZ=()=>({VizletWidth:size().w,VizletHeight:size().h});
function calcExpr(src,get){ // a setting's formula: numbers, its own settings, VizletWidth / VizletHeight, maths functions and signs
  if(/[^0-9a-zA-Z_+\-*/%().,\s^?:<>=!&|]/.test(src))throw 'a sign StarCalc doesn\'t know';
  let js=src.replace(/\^/g,'**').replace(/[A-Za-z_][A-Za-z0-9_]*/g,w=>{if(w==='VizletWidth')return size().w;if(w==='VizletHeight')return size().h;if(w==='pi')return 'Math.PI';if(w in FN)return 'F.'+w;const v=get(w);if(v===undefined)throw `"${w}" isn't one of this Engram's settings or a function`;return '('+v+')';});
  let r;try{r=Function('F','return ('+js+');')(FN);}catch(x){throw 'it can\'t be read: check the brackets and signs';}
  if(typeof r==='boolean')r=r?1:0;if(!isFinite(r))throw 'it doesn\'t give a number';return r;}
function settingVals(e){ // every setting worked out: {vals, errs}
  const out={},errs={},busy=[];
  const get=n=>{if(n in errs)throw errs[n];if(n in out)return out[n];if(!(n in e.settings))return undefined;const v=e.settings[n];
    if(typeof v!=='string')return out[n]=typeof v==='boolean'?(v?1:0):v;
    if(busy.includes(n))throw `${[...busy.slice(busy.indexOf(n)),n].join(' → ')}: these settings use each other in a circle`;
    busy.push(n);try{return out[n]=calcExpr(v,get);}finally{busy.pop();}};
  Object.keys(e.settings).forEach(n=>{try{get(n);}catch(x){errs[n]=String(x);out[n]=NaN;}});
  return {vals:out,errs};}
function ptNum(v,vals){if(typeof v!=='string')return v;try{return calcExpr(v,n=>vals[n]);}catch(x){return 0;}}
const ptRes=(q,vals)=>({...q,x:ptNum(q.x,vals),y:ptNum(q.y,vals)});
const isFx=q=>typeof q.x==='string'||typeof q.y==='string';
function resolved(e){const {vals}=settingVals(e),r={};Object.entries(e.settings).forEach(([k,v])=>{r[k]=typeof v==='string'?(isFinite(vals[k])?vals[k]:0):v;});
  const out={...e,settings:r};if(e.line)out.line={start:ptRes(e.line.start,vals),end:ptRes(e.line.end,vals)};if(e.path)out.path=e.path.map(q=>ptRes(q,vals));return out;}
function calcVars(e){const V={...VZ()};Object.entries(resolved(e).settings).forEach(([k,v])=>V[k]=typeof v==='boolean'?(v?1:0):v);
  const L=e.look||LOOK_TILE,pv=e.pivot||{x:0,y:0};Object.assign(V,{Fill:L.fill?1:0,FillAlpha:L.alpha,OutlineOn:L.outlineOn?1:0,Outline:L.outline,DashSpacing:L.dashSpacing,OutlineAlpha:L.outlineAlpha});return V;}
/* the formula behind each Formula preset, runnable here (StarCalc slice 6 brings the real ones) */
const CALC={
 Ellipse:`x = cos(t * 2 * pi) * Width / 2
y = sin(t * 2 * pi) * Height / 2`,
 Rectangle:`// walk the 4 sides; RoundedCorners is drawn natively for now
w = Width / 2
h = Height / 2
x = walkx(t, -w, -h, w, -h, w, h, -w, h)
y = walky(t, -w, -h, w, -h, w, h, -w, h)`,
 Triangle:`// bottom left, bottom right, top point
w = Width / 2
h = Height / 2
top = TopPointPosition * w
x = walkx(t, -w, h, w, h, top, -h)
y = walky(t, -w, h, w, h, top, -h)`,
 Polygon:`i = floor(t * Sides)
u = t * Sides - i
a0 = rad(StartAngle + 360 * i / Sides)
a1 = rad(StartAngle + 360 * (i + 1) / Sides)
x = lerp(cos(a0), cos(a1), u) * Width / 2
y = lerp(sin(a0), sin(a1), u) * Height / 2`,
 Trapezoid:`b = BottomWidth / 2
p = TopWidth / 2
h = Height / 2
x = walkx(t, -b, h, b, h, TopOffset + p, -h, TopOffset - p, -h)
y = walky(t, -b, h, b, h, TopOffset + p, -h, TopOffset - p, -h)`,
 Star:`n = PointCount * 2
i = floor(t * n)
u = t * n - i
r0 = i % 2 == 0 ? OuterRadius : InnerRadius
r1 = i % 2 == 0 ? InnerRadius : OuterRadius
a0 = rad(StartAngle + 180 * i / PointCount)
a1 = rad(StartAngle + 180 * (i + 1) / PointCount)
x = lerp(cos(a0) * r0, cos(a1) * r1, u)
y = lerp(sin(a0) * r0, sin(a1) * r1, u)`,
 Arc:`// out along the outer edge, back along the inner edge
out = t < 0.5
a = rad(StartAngle + Sweep * (out ? t * 2 : 2 - t * 2))
r = out ? Radius : max(0, Radius - Thickness)
x = cos(a) * r
y = sin(a) * r`,
 Cross:`a = ArmLength
h = ArmThickness / 2
px = walkx(t, -a, -h, -h, -h, -h, -a, h, -a, h, -h, a, -h, a, h, h, h, h, a, -h, a, -h, h, -a, h)
py = walky(t, -a, -h, -h, -h, -h, -a, h, -a, h, -h, a, -h, a, h, h, h, h, a, -h, a, -h, h, -a, h)
x = px * cos(rad(Angle)) - py * sin(rad(Angle))
y = px * sin(rad(Angle)) + py * cos(rad(Angle))`,
 Arrow:`l = Length / 2
w = HeadWidth / 2
k = l - HeadLength
s = Shaft ? ShaftThickness / 2 : 0
x = walkx(t, -l, -s, k, -s, k, -w, l, 0, k, w, k, s, -l, s)
y = walky(t, -l, -s, k, -s, k, -w, l, 0, k, w, k, s, -l, s)`,
 Heart:`k = Size / 30
a = t * 2 * pi
x = 16 * sin(a)^3 * k * WidthToHeightRatio
y = -(13 * cos(a) - 5 * cos(2 * a) - 2 * cos(3 * a) - cos(4 * a)) * k - 2 * k`,
 Custom:`// your own shape: x and y as t runs 0 to 1
r = Size * (1 + Wobble * sin(t * Petals * 2 * pi))
x = cos(t * 2 * pi) * r
y = sin(t * 2 * pi) * r`,
};
const formulaOf=e=>e.code!=null?e.code:CALC[e.shape];
const editable=e=>e.shape==='Custom'||!!CALC[e.shape];

/* a stretch from a to b bowed by "bend" px at its middle: + = left of the direction of travel (up on a left-to-right stretch), like Line's BendAmount */
function bendCtrl(a,b,bend){const dx=b.x-a.x,dy=b.y-a.y,l=Math.hypot(dx,dy)||1;return {x:(a.x+b.x)/2+dy/l*bend*2,y:(a.y+b.y)/2-dx/l*bend*2};}
function bendMid(a,b,bend){const dx=b.x-a.x,dy=b.y-a.y,l=Math.hypot(dx,dy)||1;return {x:(a.x+b.x)/2+dy/l*bend,y:(a.y+b.y)/2-dx/l*bend};}
function pathD(ps,closed){const seg=(a,b)=>b.bend?`Q${f2(bendCtrl(a,b,b.bend).x)} ${f2(bendCtrl(a,b,b.bend).y)} ${b.x} ${b.y}`:`L${b.x} ${b.y}`;
  let d=`M${ps[0].x} ${ps[0].y}`;for(let i=1;i<ps.length;i++)d+=seg(ps[i-1],ps[i]);if(closed)d+=seg(ps[ps.length-1],ps[0])+'Z';return d;}

/* ---------- geometry: SVG for a shape (centre 0,0; y down; degrees, 0 right, 90 down) ---------- */
function geometry(e,look){
  const s=e.settings, L=look, fillC=L.fill?L.colour:'none', fa=L.alpha;
  const dash={Solid:'',Dashed:`stroke-dasharray="${(L.outline||1)*3} ${L.dashSpacing}"`,Dotted:`stroke-dasharray="0.1 ${L.dashSpacing+(L.outline||1)}" stroke-linecap="round"`}[L.outlineStyle];
  const outline=L.outlineOn&&L.outline>0?`stroke="${L.outlineColour}" stroke-opacity="${L.outlineAlpha}" stroke-width="${L.outline}" stroke-linejoin="round" ${dash}`:'stroke="none"';
  const solid=`fill="${fillC}" fill-opacity="${fa}" ${outline}`;
  const lineSt=(w,extra='')=>`fill="none" stroke="${L.colour}" stroke-opacity="${fa}" stroke-width="${w}" ${extra}`;
  const pts=a=>a.map(p=>f2(p[0])+','+f2(p[1])).join(' ');
  const num=(k,lo,hi)=>Math.max(lo,Math.min(hi,Math.round(s[k])));
  switch(e.shape){
  case 'Ellipse': return `<ellipse rx="${s.Width/2}" ry="${s.Height/2}" ${solid}/>`;
  case 'Rectangle': return `<rect x="${-s.Width/2}" y="${-s.Height/2}" width="${s.Width}" height="${s.Height}" rx="${s.RoundedCorners?s.CornerRadius:0}" ${solid}/>`;
  case 'Triangle': return `<polygon points="${pts([[-s.Width/2,s.Height/2],[s.Width/2,s.Height/2],[s.TopPointPosition*s.Width/2,-s.Height/2]])}" ${solid}/>`;
  case 'Polygon':{const n=num('Sides',3,100);return `<polygon points="${pts([...Array(n)].map((_,i)=>{const a=R(s.StartAngle+360*i/n);return [Math.cos(a)*s.Width/2,Math.sin(a)*s.Height/2];}))}" ${solid}/>`;}
  case 'Trapezoid': return `<polygon points="${pts([[-s.BottomWidth/2,s.Height/2],[s.BottomWidth/2,s.Height/2],[s.TopOffset+s.TopWidth/2,-s.Height/2],[s.TopOffset-s.TopWidth/2,-s.Height/2]])}" ${solid}/>`;
  case 'Star':{const n=num('PointCount',2,100);return `<polygon points="${pts([...Array(n*2)].map((_,i)=>{const a=R(s.StartAngle+180*i/n),r=i%2?s.InnerRadius:s.OuterRadius;return [Math.cos(a)*r,Math.sin(a)*r];}))}" ${solid}/>`;}
  case 'Line':{const a=e.line.start,b=e.line.end,dx=b.x-a.x,dy=b.y-a.y,l=Math.hypot(dx,dy)||1;
    const cx=(a.x+b.x)/2+dy/l*s.BendAmount*2, cy=(a.y+b.y)/2-dx/l*s.BendAmount*2;
    return `<path d="M${a.x} ${a.y} Q${f2(cx)} ${f2(cy)} ${b.x} ${b.y}" ${lineSt(s.Thickness,`stroke-linecap="${{Flat:'butt',Round:'round',Square:'square'}[e.endCaps]}" ${s.Dashed?`stroke-dasharray="${s.DashLength} ${s.GapLength}"`:''}`)}/>`;}
  case 'Path':{const p=pathD(e.path,s.Closed),d=s.Dashed?`stroke-dasharray="${s.DashLength} ${s.GapLength}"`:'';
    return s.Closed?`<path d="${p}" fill="${fillC}" fill-opacity="${fa}" stroke="${L.outlineOn?L.outlineColour:L.colour}" stroke-width="${s.Thickness}" stroke-linejoin="round" ${d}/>`
                   :`<path d="${p}" ${lineSt(s.Thickness,`stroke-linejoin="round" stroke-linecap="round" ${d}`)}/>`;}
  case 'Arc':{const r2=s.Radius,r1=Math.max(0,s.Radius-s.Thickness),sw=Math.max(-360,Math.min(360,s.Sweep));
    if(Math.abs(sw)>=360) return `<path fill-rule="evenodd" d="M${r2} 0A${r2} ${r2} 0 1 1 ${-r2} 0A${r2} ${r2} 0 1 1 ${r2} 0Z${r1>0?`M${r1} 0A${r1} ${r1} 0 1 0 ${-r1} 0A${r1} ${r1} 0 1 0 ${r1} 0Z`:''}" ${solid}/>`;
    const a0=R(s.StartAngle),a1=R(s.StartAngle+sw),big=Math.abs(sw)>180?1:0,sd=sw>0?1:0,P_=(r,a)=>f2(Math.cos(a)*r)+' '+f2(Math.sin(a)*r);
    return `<path d="M${P_(r2,a0)}A${r2} ${r2} 0 ${big} ${sd} ${P_(r2,a1)}${r1>0?`L${P_(r1,a1)}A${r1} ${r1} 0 ${big} ${1-sd} ${P_(r1,a0)}`:'L0 0'}Z" ${solid}/>`;}
  case 'Cross':{const a=s.ArmLength,t=s.ArmThickness;return `<g transform="rotate(${s.Angle})"><path d="M${-a} ${-t/2}H${-t/2}V${-a}H${t/2}V${-t/2}H${a}V${t/2}H${t/2}V${a}H${-t/2}V${t/2}H${-a}Z" ${solid}/></g>`;}
  case 'Arrow':{const l=s.Length/2,hw=s.HeadWidth/2,hl=s.HeadLength,st=s.ShaftThickness/2;
    return s.Shaft?`<polygon points="${pts([[-l,-st],[l-hl,-st],[l-hl,-hw],[l,0],[l-hl,hw],[l-hl,st],[-l,st]])}" ${solid}/>`
                  :`<polygon points="${pts([[-hl/2,-hw],[hl/2,0],[-hl/2,hw]])}" ${solid}/>`;}
  case 'Crosshair':{const g=s.CentreGap,a=s.ArmLength+g;return `<path d="M${g} 0H${a}M${-g} 0H${-a}M0 ${g}V${a}M0 ${-g}V${-a}" ${lineSt(s.Thickness)}/>${s.CentreDot?`<circle r="${s.Thickness*1.2}" fill="${L.colour}" fill-opacity="${fa}"/>`:''}`;}
  case 'TickMarks':{const n=num('Count',1,100),full=Math.abs(s.Sweep)>=360;let d='';
    for(let i=0;i<n;i++){const a=R(s.StartAngle+s.Sweep*i/(full||n<2?n:n-1)),c=Math.cos(a),sn=Math.sin(a);d+=`M${f2(c*(s.Radius-s.TickLength))} ${f2(sn*(s.Radius-s.TickLength))}L${f2(c*s.Radius)} ${f2(sn*s.Radius)}`;}
    return `<path d="${d}" ${lineSt(s.Thickness,'stroke-linecap="butt"')}/>`;}
  case 'BracketCorners':{const w=s.Width/2,h=s.Height/2,a=s.CornerArmLength;
    return `<path d="M${-w} ${-h+a}V${-h}H${-w+a}M${w-a} ${-h}H${w}V${-h+a}M${w} ${h-a}V${h}H${w-a}M${-w+a} ${h}H${-w}V${h-a}" ${lineSt(s.Thickness,'stroke-linejoin="miter"')}/>`;}
  case 'Heart':{const k=s.Size/30;return `<polygon points="${pts([...Array(72)].map((_,i)=>{const t=i/72*2*Math.PI;return [16*Math.sin(t)**3*k*s.WidthToHeightRatio,-(13*Math.cos(t)-5*Math.cos(2*t)-2*Math.cos(3*t)-Math.cos(4*t))*k-2*k];}))}" ${solid}/>`;}
  case 'Text':{const an={Left:'start',Centre:'middle',Right:'end'}[e.text.align];
    return `<text class="tw" text-anchor="${an}" dominant-baseline="central" font-family="${esc(e.text.font)}" font-size="${s.FontSize}" font-weight="${s.Bold?700:400}" font-style="${s.Italic?'italic':'normal'}" ${solid}>${esc(e.text.content)}</text>${e.frame?'<rect x="-25" y="-15" width="50" height="30" rx="3" fill="none" stroke="#cfd6df" stroke-width="1.5" stroke-dasharray="4 3"/>':''}`;}
  case 'Grid':return gridSvg(e,L);
  case 'Custom':{let fn,V=calcVars(e);try{fn=compileCalc(formulaOf(e),Object.keys(V));}catch(err){return '';}
    const n=Math.max(3,Math.min(2000,Math.round(s.Steps))),a=[];for(let i=0;i<n+(s.Closed?0:1);i++){const t=i/n;let q;try{q=fn(V,t);}catch(x){return '';}if(isFinite(q[0])&&isFinite(q[1]))a.push(q);}
    return s.Closed?`<polygon points="${pts(a)}" ${solid}/>`:`<polyline points="${pts(a)}" ${lineSt(2,'stroke-linejoin="round"')}/>`;}
  }
  return '';
}
function gridSvg(e,L){
  const s=e.settings,w=s.Width/2,h=s.Height/2,th=s.Thickness,c=L.colour,a=L.alpha;
  const st=(o,wid)=>`fill="none" stroke="${c}" stroke-opacity="${o}" stroke-width="${wid}"`;
  const bySize=e.gridCells==='Size'&&e.grid!=='Polar';
  const C=bySize?Math.max(1,Math.min(400,Math.floor(2*w/Math.max(2,s.CellWidth)))):Math.max(1,Math.min(100,Math.round(s.Columns))),Rw=bySize?Math.max(1,Math.min(400,Math.floor(2*h/Math.max(2,s.CellHeight)))):Math.max(1,Math.min(100,Math.round(s.Rows)));
  if(bySize){ // fixed cell size, lines from the centre outward, edge lines where the grid ends
    const cw=Math.max(2,s.CellWidth),ch=Math.max(2,s.CellHeight),xs=[],ys=[];
    for(let x=0;x<=w+0.01;x+=cw){xs.push(x);if(x)xs.push(-x);} for(let y=0;y<=h+0.01;y+=ch){ys.push(y);if(y)ys.push(-y);}
    if(e.grid==='Dots'){let d='';xs.forEach(x=>ys.forEach(y=>{d+=`<circle cx="${f2(x)}" cy="${f2(y)}" r="${s.DotSize/2}"/>`;}));return `<g fill="${c}" fill-opacity="${a}">${d}</g>`;}
    let d='';xs.forEach(x=>{d+=`M${f2(x)} ${-h}V${h}`;});ys.forEach(y=>{d+=`M${-w} ${f2(y)}H${w}`;});
    const sub=Math.max(0,Math.min(20,Math.round(s.Subdivisions)));let mi='';
    if(sub>0){const sx=cw/(sub+1),sy=ch/(sub+1);for(let x=sx;x<=w;x+=sx){if(Math.abs(x/cw-Math.round(x/cw))<1e-6)continue;mi+=`M${f2(x)} ${-h}V${h}M${f2(-x)} ${-h}V${h}`;}for(let y=sy;y<=h;y+=sy){if(Math.abs(y/ch-Math.round(y/ch))<1e-6)continue;mi+=`M${-w} ${f2(y)}H${w}M${-w} ${f2(-y)}H${w}`;}}
    return `${mi?`<path d="${mi}" ${st(a*0.35,th*0.5)}/>`:''}<path d="${d}" ${st(a,th)}/>${s.Border?`<rect x="${-w}" y="${-h}" width="${2*w}" height="${2*h}" ${st(a,th)}/>`:''}${s.CentreLines?`<path d="M${-w} 0H${w}M0 ${-h}V${h}" ${st(a,th*2)}/>`:''}`;
  }
  let major='',minor='',centre='';
  if(e.grid==='Polar'){
    const rings=Math.max(1,Math.min(100,Math.round(s.Rings))),sp=Math.max(0,Math.min(100,Math.round(s.Spokes)));
    for(let k=1;k<=rings;k++){if(k===rings&&!s.Border)continue;major+=`<ellipse rx="${f2(w*k/rings)}" ry="${f2(h*k/rings)}"/>`;}
    let d='';for(let i=0;i<sp;i++){const an=R(s.StartAngle+360*i/sp);d+=`M0 0L${f2(Math.cos(an)*w)} ${f2(Math.sin(an)*h)}`;}
    if(s.CentreLines) centre=`<path d="M${-w} 0H${w}M0 ${-h}V${h}" ${st(a,th*2)}/>`;
    return `<g ${st(a,th)}>${major}</g><path d="${d}" ${st(a*0.6,th)}/>${centre}`;
  }
  if(e.grid==='Dots'){let d='';for(let i=0;i<=C;i++)for(let j=0;j<=Rw;j++){const edge=i===0||j===0||i===C||j===Rw;if(edge&&!s.Border)continue;
      d+=`<circle cx="${f2(-w+2*w*i/C)}" cy="${f2(-h+2*h*j/Rw)}" r="${s.DotSize/2}"/>`;}
    return `<g fill="${c}" fill-opacity="${a}">${d}</g>`;}
  const sub=Math.max(0,Math.min(20,Math.round(s.Subdivisions)));
  for(let i=0;i<=C;i++){const x=f2(-w+2*w*i/C);if((i===0||i===C)&&!s.Border)continue;major+=`M${x} ${-h}V${h}`;}
  for(let j=0;j<=Rw;j++){const y=f2(-h+2*h*j/Rw);if((j===0||j===Rw)&&!s.Border)continue;major+=`M${-w} ${y}H${w}`;}
  if(sub>0){for(let i=0;i<C*(sub+1);i++){if(i%(sub+1)===0)continue;const x=f2(-w+2*w*i/(C*(sub+1)));minor+=`M${x} ${-h}V${h}`;}
            for(let j=0;j<Rw*(sub+1);j++){if(j%(sub+1)===0)continue;const y=f2(-h+2*h*j/(Rw*(sub+1)));minor+=`M${-w} ${y}H${w}`;}}
  if(s.CentreLines) centre=`<path d="M${-w} 0H${w}M0 ${-h}V${h}" ${st(a,th*2)}/>`;
  return `${minor?`<path d="${minor}" ${st(a*0.35,th*0.5)}/>`:''}<path d="${major}" ${st(a,th)}/>${centre}`;
}
const LOOK_TILE={fill:true,colour:'#cfd6df',alpha:.85,outlineOn:false,outline:0,outlineStyle:'Solid',dashSpacing:4,outlineColour:'#fff',outlineAlpha:1};
const shapeLabel=sh=>({TickMarks:'Tick marks',BracketCorners:'Bracket corners',Custom:'Custom formula'}[sh]||sh);
/* the settings a shape shows (a Grid hides the ones its style does not use) */
const shown=e=>e.shape==='Grid'?gridShows(e):Object.keys(e.settings);
/* a shape's own box, measured once for every size it has */
const NS='http://www.w3.org/2000/svg',seen=new Map();let probe;
function box(e){const q=resolved(e),h=geometry(q,{...LOOK_TILE,outlineOn:false});if(seen.has(h))return seen.get(h);
  if(!probe){probe=document.createElementNS(NS,'svg');probe.style.cssText='position:absolute;width:0;height:0;visibility:hidden';document.body.appendChild(probe);}
  probe.innerHTML=h;let b=[0,0];try{const g=probe.getBBox();b=[2*Math.max(Math.abs(g.x),Math.abs(g.x+g.width)),2*Math.max(Math.abs(g.y),Math.abs(g.y+g.height))];}catch(x){}
  if(seen.size>400)seen.clear();seen.set(h,b);return b;}
const api={size:()=>({w:400,h:300}),shown,box,KIND,OWN,gridShows,LINE0,PATH0,GROUPS,presetNamed,FN,compileCalc,calcExpr,settingVals,ptNum,ptRes,isFx,resolved,calcVars,formulaOf,editable,bendCtrl,bendMid,pathD,geometry,LOOK_TILE,shapeLabel};
return api;})();
