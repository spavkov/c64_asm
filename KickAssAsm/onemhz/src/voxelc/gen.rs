// voxelc: data generator + exact simulator of the C64 renderer.
//   gen data            writes src/voxelc/data/*
//   gen sim out.png t0,t1,...   pictures at frames after the downbeat (3 per row)
//   gen map out.png
use std::f64::consts::PI;
const PAL: [[u8;3];16] = [[0,0,0],[255,255,255],[0xab,0x3c,0x65],[0x87,0xf0,0xcb],[0xb2,0x3d,0xef],[0x5e,0xd6,0x38],[0x3a,0x31,0xff],[0xff,0xff,0x3b],[0xb7,0x64,0x18],[0x81,0x4c,0],[0xea,0x79,0xa3],[0x62,0x62,0x62],[0x94,0x94,0x94],[0xb2,0xff,0x8d],[0x81,0x78,0xff],[0xcd,0xcd,0xcd]];
// ---------------------------------------------------------------- engine constants (same as main.asm)
const MU:usize=128; const MV:usize=16;       // map cells: 1 unit wide, 4 units deep (64 units, wraps)
const GU:usize=64; const GV:usize=16;        // stored control points, 2 x 4 units apart
const F:f64=180.0;                           // focal length in pixels
const HS:f64=0.34;                           // units per height level (0-31)
const NLEV:usize=34;
const BIAS:i32=64;                           // p = pixels above the bottom of the screen + BIAS
const NR:usize=16;                           // rows of terrain
// ---------------------------------------------------------------- terrain
const SH:i32=32; // h(u,v+64) = h(u+SH,v): the world only repeats after 256 units
const DMAX:f64=8.0; // deepest water, half levels
fn hash(x:i64,y:i64,s:i64)->f64{ let mut h=(x*374761393+y*668265263+s*2147483647) as u64; h=(h^(h>>13)).wrapping_mul(1274126177); h^=h>>16; h=h.wrapping_mul(0x9E3779B97F4A7C15); h^=h>>31; (h%100000) as f64/100000.0 }
fn noise(x:f64,y:f64,px:i64,py:i64,s:i64)->f64{
  let xi=x.floor() as i64; let yi=y.floor() as i64; let fx=x-xi as f64; let fy=y-yi as f64;
  let g=|i:i64,j:i64|->f64{ let (jj,k)=((yi+j).rem_euclid(py),(yi+j).div_euclid(py)); let a=hash((xi+i+k*px/4).rem_euclid(px),jj,s)*2.0*PI; a.cos()*(fx-i as f64)+a.sin()*(fy-j as f64)};
  let q=|t:f64|t*t*t*(t*(t*6.0-15.0)+10.0); let (u,v)=(q(fx),q(fy));
  let a=g(0,0)*(1.0-u)+g(1,0)*u; let b=g(0,1)*(1.0-u)+g(1,1)*u; (a*(1.0-v)+b*v)*1.5 }
fn control(seed:i64)->Vec<i8>{ // heights 0..63 (two steps per height level), 0 = water
  let mut g=vec![0i8;GU*GV];
  for j in 0..GV{ for i in 0..GU{
    let (x,y)=(i as f64/GU as f64*2.0, j as f64/GV as f64); // x 0..2, y 0..1  (64 units per 1)
    let wx=0.05*noise(x*4.0,y*4.0,8,4,seed+50); let wy=0.05*noise(x*4.0,y*4.0,8,4,seed+51);
    let (xx,yy)=(x+wx,y+wy);
    let r1=1.0-(noise(xx*2.0,yy*2.0,4,2,seed)*1.5).abs().min(1.0);
    let r2=1.0-(noise(xx*6.0,yy*6.0,12,6,seed+1)*1.5).abs().min(1.0);
    let n1=noise(x*2.0+0.3,y*2.0,4,2,seed+2); let pk=noise(x*4.0,y*4.0,8,4,seed+5);
    let m=(0.75+0.9*n1).clamp(0.1,1.0);
    let v=(r1.powf(1.8)*0.8*(0.85+0.45*pk)+r2.powf(1.4)*0.28*(0.15+r1))*m-0.16;
    g[j*GU+i]=(v*13.0/HS*2.0).round().clamp(-DMAX,62.0) as i8;
  }}
  for _ in 0..8 { for j in 0..GV{ for i in 0..GU{ let l=g[j*GU+(i+GU-1)%GU].min(g[j*GU+(i+1)%GU]); if g[j*GU+i]>l+44 {g[j*GU+i]=l+44;} } } }
  dpcm(&mut g); for _ in 0..12 { if !fill(&mut g) {break;} dpcm(&mut g); } g }
/// lifts every pond of less than POND map cells and drowns every island of less than ISLE, returns whether there was one
fn fill(g:&mut Vec<i8>)->bool{ let (m,_)=build_map(g); let mut any=false;
  for (land,min) in [(false,POND),(true,ISLE)] { let wat=|u:usize,v:usize|(m[v*MU+u]>=32)==land; let mut seen=vec![false;MU*MV]; for s in 0..MU*MV{ if seen[s]||!wat(s%MU,s/MU) {continue;} let mut l=vec![s]; seen[s]=true; let mut i=0; while i<l.len(){ let (u,v)=((l[i]%MU) as i32,(l[i]/MU) as i32); i+=1; for (du,dv) in [(1,0),(-1,0),(0,1),(0,-1)]{ let r=v+dv; let q=r.rem_euclid(MV as i32) as usize*MU+(u+du+r.div_euclid(MV as i32)*SH).rem_euclid(MU as i32) as usize; if !seen[q]&&wat(q%MU,q/MU) {seen[q]=true; l.push(q);} } }
    if l.len()<min { any=true; for q in l{ let (u,v)=(q%MU,q/MU); for k in [u/2,(u+1)/2%GU]{ g[v*GU+k]=if land {g[v*GU+k].min(-3)} else {g[v*GU+k].max(3)}; } } } } } any }
const POND:usize=8; const ISLE:usize=12;
const DT:[i32;16]=[0,1,-1,2,-2,3,-3,5,-5,8,-8,12,-12,18,-18,26];
/// replaces the heights by what 4 bit steps can store (planar prediction); returns the codes
fn dpcm(g:&mut Vec<i8>)->Vec<u8>{ let mut out=vec![]; for j in 0..GV{ let mut acc=0i32; for i in 0..GU{ let up=if j==0 {0} else {g[(j-1)*GU+i] as i32}; let want=g[j*GU+i] as i32;
    let k=(0..16).min_by_key(|k|{ let v=up+acc+DT[*k]; (v-want).abs()*2+(if (v < -8) || (v > 72) {99} else {0})+((*k > 0) as i32) }).unwrap(); acc+=DT[k]; g[j*GU+i]=(up+acc) as i8; out.push(k as u8); } } out }
/// what the C64 does with the control points: midpoint subdivision, then slope shading. byte = shade<<5 | height
fn build_map(g:&[i8])->(Vec<u8>,Vec<i32>){
  let mut h=vec![0i32;MU*MV]; // 4 steps per level
  for j in 0..GV{ for i in 0..GU{ h[j*MU+i*2]=g[j*GU+i] as i32*2; } }
  for j in 0..GV{ for i in 0..GU{ let a=h[j*MU+i*2]; let b=h[j*MU+(i*2+2)%MU]; h[j*MU+i*2+1]=(a+b)>>1; } }
  let mut m=vec![0u8;MU*MV];
  for v in 0..MV{ for u in 0..MU{ let at=|du:i32,dv:i32|{ let r=v as i32+dv; h[r.rem_euclid(MV as i32) as usize*MU+(u as i32+du+r.div_euclid(MV as i32)*SH).rem_euclid(MU as i32) as usize] };
    let q=if u>=126 {at(2,1)} else {at(2,0)}; let q=q-at(-2,0)+(at(0,1)>>3)-(at(0,-1)>>3); assert!(q.abs()<128); let th=[-24,-8,9,24];
    let sh= if at(0,0)<2 {0} else { 1+th.iter().filter(|t|q>=**t).count() };
    m[v*MU+u]=if sh==0 {((2-h[v*MU+u]).clamp(0,31)) as u8} else {((sh as u8)<<5)|(h[v*MU+u]>>2) as u8}; }} (m,h) }
// ---------------------------------------------------------------- tables
struct Tab{ s8:Vec<u8>, lev:Vec<u8>, proj:Vec<Vec<u8>>, off:Vec<Vec<u8>> }
fn zidx(z8:i32)->usize{ // z in 1/8 units, 88.. -> 0..255
  (if z8<216 {z8-88} else if z8<344 {128+(z8-216)/2} else {192+(z8-344)/4}).clamp(0,255) as usize }
fn zof(i:usize)->f64{ (if i<128 {88.0+i as f64+0.5} else if i<192 {216.0+(i as f64-128.0)*2.0+1.0} else {344.0+(i as f64-192.0)*4.0+2.0})/8.0 }
/// the same integer arithmetic as init.asm. z2 = distance in 1/16 units
fn tables()->Tab{ let mut t=Tab{s8:vec![],lev:vec![],proj:vec![],off:vec![]}; let grow=|x:u32|{let q=x>>5; x+q+(q>>1)};
  let mut thr=grow(14*16*32); let mut lev=0u8; let (mut z2,mut q,mut p)=(177u32,255u32,177*255u32);
  for i in 0..256{ while z2>(thr>>5) {thr=grow(thr); lev+=1;} t.s8.push(q as u8); t.lev.push(lev);
    let d=if i<128 {2} else if i<192 {4} else {8}; z2+=d; p+=q*d; while p>=46080 { p-=z2; q-=1; } }
  let mut pi=(HS*F/(14.0*1.0234)*256.0*32.0) as u32; let mut oi=(8.0*14.0*1.0234/F*256.0*32.0) as u32;
  for l in 0..NLEV+NFLAT{ let i=(pi>>5) as i32; let o=(oi>>5) as i32; t.proj.push((0..32).map(|h|((h*i+128)>>8) as u8).collect()); if l<NLEV {t.off.push((0..41).map(|c|((64*256+128-20*o+c*o)>>8) as u8).collect());}
    oi=grow(oi); for _ in 0..(if l<NLEV-1 {1} else if l==NLEV-1 {7} else {8}) { let q=pi>>5; pi=pi-q-(q>>1)+(q>>4); } } t }
// ---------------------------------------------------------------- characters
const BAY:[[f64;4];4]=[[0.5,8.5,2.5,10.5],[12.5,4.5,14.5,6.5],[3.5,11.5,1.5,9.5],[15.5,7.5,13.5,5.5]];
fn lvpix(lv:f64,x:usize,y:usize,hi:bool)->u8{ // level 1..5 -> bit pair
  let v=(lv-1.0)/4.0; let th=BAY[y&3][x&3]/16.0;
  if hi { if v>th {2} else {3} } else { let v=v*2.0; let b=v.floor(); let q=b as i32+ if v-b>th {1} else {0}; [2u8,3,1][q.clamp(0,2) as usize] } }
const SKYB:[[f64;4];4]=[[0.5,8.5,2.5,10.5],[12.5,4.5,14.5,6.5],[3.5,11.5,1.5,9.5],[15.5,7.5,13.5,5.5]];
/// sky characters: 4 rows from one colour to the next, line 0-31
fn sky4(l:usize,x:usize)->u8{ let d=l as f64*16.0/31.0; if d>SKYB[l&3][x] {1} else {0} }
fn inside(shape:usize,x:usize,y:usize)->bool{ // is the pixel below the ridge line?
  let hh=(7-y) as f64+0.5; let xx=(x as f64+0.5)*2.0; let lv=[1.33,4.0,6.67];
  if shape<9 { let (l,r)=(lv[shape/3],lv[shape%3]); hh<l+(r-l)*xx/8.0 }
  else if shape<21 { let k=shape-9; let s=lv[k%3]; let mir=(k/3)&1==1; let up=k/6==1; let x2=if mir {8.0-xx} else {xx};
     if !up { x2>4.0 || hh<s+(8.0-s)*x2/4.0 } else { x2>4.0 && hh<s*(x2-4.0)/4.0 } }
  else { let x2=if shape==22 {8.0-xx} else {xx}; x2>4.0 } }
#[derive(Clone,Copy,PartialEq)] enum Ch{Solid(u8,u8),Edge(u8,u8,u8)} // levels 0 = sky/water, 1..5
fn chpix(c:Ch,x:usize,y:usize,hi:bool)->u8{
  let ter=|lv:f64|->u8{ if lv<0.5 {0} else {lvpix(lv,x,y,hi)} };
  match c{ Ch::Solid(l,r)=>{ if l==0||r==0 { ter(if x<2 {l} else {r} as f64) } else { ter(l as f64+(r as f64-l as f64)*(x as f64+0.5)/4.0) } }
    Ch::Edge(a,b,s)=>ter(if inside(s as usize,x,y){a}else{b} as f64) } }
// ---------------------------------------------------------------- character sets
/// pairs: (5 levels, sky) then (a,b): 21 shapes each. Returns the set and the table pair*21+shape -> character
fn charset(hi:bool)->(Vec<u8>,Vec<u8>,Vec<u8>){ let mut ch:Vec<Option<Ch>>=vec![None;256]; for x in 0..6u8{ for y in 0..6u8{ ch[(x|y<<3) as usize]=Some(Ch::Solid(x,y)); ch[(x|y<<3|0x40) as usize]=Some(Ch::Solid(y,x)); } }
  let mut tab=vec![]; let mut have:Vec<(Ch,u8)>=vec![];
  for (a,b) in PAIRS{ for s in 0..21u8{ let s2= if a==0 { WMAP[s as usize] } else if a.abs_diff(b)==2 && b!=0 { let q=match s {0..=8=>(s/3,s%3),9..=11=>(s-9,2),12..=14=>(2,s-12),15..=17=>(0,s-15),_=>(s-18,0)}; let q=match q {(0,2)=>(0,1),(2,0)=>(1,0),q=>q}; q.0*3+q.1 } else {s};
      let c=Ch::Edge(a,b,s2); let n=if let Some(q)=have.iter().find(|q|q.0==c) {q.1} else { let n=(0..256).find(|i|ch[*i].is_none()).unwrap_or(255); if n<255 {ch[n]=Some(c);} have.push((c,n as u8)); n as u8 }; tab.push(n); } }
  if !hi {println!("characters used {}",ch.iter().filter(|c|c.is_some()).count());}
  let mut o=vec![]; for c in &ch{ for y in 0..8{ let mut b=0u8; for x in 0..4{ b=b*4+c.map(|c|chpix(c,x,y,hi)).unwrap_or(0); } o.push(b); } } (o.clone(),vec![],tab) }
const WMAP:[u8;21]=[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20];
const PAIRS:[(u8,u8);8]=[(1,0),(3,0),(5,0),(1,5),(5,1),(0,1),(0,3),(0,5)];
// ---------------------------------------------------------------- camera, moods
#[derive(Clone,Copy,Debug)] struct Cam{u:f64,v:f64,alt:f64,hor:f64,head:f64,roll:f64}
/// colours per character row: a = $d021 (sky, water), b = $d022 (rows 0-12: next sky colour, below: lit land), c = $d023 (rows 0-12: lit land, below: dark land), d = colour RAM (rows 0-12: dark land, below: middle)
#[derive(Clone)] struct Mood{ a:Vec<u8>,b:Vec<u8>,c:Vec<u8>,d:Vec<u8>, range:u8, disc:(i32,i32,u8,u8), cloud:u8, stars:bool }
/// the palettes of main.asm: 25 x \$d021, \$d022, \$d023, colour RAM (rows 0-8: number of the sky character), mountains, clouds
fn moods()->Vec<Mood>{ let src=std::fs::read_to_string(std::env::var("PAL").unwrap_or("src/voxelc/main.asm".into())).unwrap(); let disc=[(-100,0,1,7),(200,8,1,7),(200,22,7,7),(200,20,1,15)];
  ["p_day:","p_gold:","p_dusk:","p_night:"].iter().enumerate().map(|(i,n)|{ let p=src.find(&format!("\n{}",n)).unwrap()+1; let mut v:Vec<u8>=vec![]; for l in src[p..].lines(){ let q=match l.find(".byte") {Some(q)=>q,None=>break}; for t in l[q+5..].split(';').next().unwrap().split(','){ let t=t.trim(); v.push(match t{"SOLID"=>0xf3,"G0"=>0xf4,"G1"=>0xf5,"G2"=>0xf6,"G3"=>0xf7,_=>t.parse().unwrap()}); } if v.len()>=102 {break;} }
    Mood{a:v[0..25].to_vec(),b:v[25..50].to_vec(),c:v[50..75].to_vec(),d:v[75..100].to_vec(),range:v[100],disc:disc[i],cloud:v[101],stars:i==3} }).collect() }


/// camera at frame t after the downbeat: the same integration as in the interrupt, with the tables from main.asm
fn cam(t:i32)->Cam{ let p=path(t,None); p[p.len()-1] }
fn path(t:i32,start:Option<(i32,i32)>)->Vec<Cam>{ let src=std::fs::read_to_string(std::env::var("SRC").unwrap_or("src/voxelc/main.asm".into())).unwrap();
  let tab=|n:&str|->Vec<i32>{ let l=src.lines().find(|l|l.starts_with(n)).unwrap(); let l=&l[l.find(".byte").unwrap()+5..]; l.split(';').next().unwrap().split(',').map(|x|x.trim().parse::<i32>().unwrap_or(0)).collect() };
  let eq=|n:&str|->i32{ let l=src.lines().find(|l|l.starts_with(n)&&l.contains('=')).unwrap(); l.split('=').nth(1).unwrap().split(';').next().unwrap().trim().parse().unwrap() };
  let (al,hd,ini)=(tab("s_alt:"),tab("s_head:"),tab("camini:")); let (s1,s2)=(eq("SPD1"),eq("SPD2"));
  let mut u=(ini[1]*65536+ini[0]*256) as i64; let mut v=(ini[3]*256+ini[2]) as i64; let en=|n:&str|std::env::var(n).ok().map(|s|s.parse::<i32>().unwrap()); if let Some(x)=en("U0") {u=x as i64*65536;} if let Some(x)=en("V0") {v=x as i64*256;} if let Some((a,b))=start {u=a as i64*65536; v=b as i64*256;} fly(t,u,v,ini[11],&al,&hd,s1,s2) }
/// the flight: start, first altitude, targets per bar for altitude and heading, speeds
fn fly(t:i32,u:i64,v:i64,a0:i32,al:&[i32],hd:&[i32],s1:i32,s2:i32)->Vec<Cam>{ let mut out=vec![]; let (mut u,mut v)=(u,v); let mut a=[a0*256,a0*256]; let mut h=[0i32,0]; let mut camh=0i32; let mut du=0i64;
  let sm=|x:i32,y:i32|x+((y-x)>>4);
  for f in 0..=t.max(0){ out.push(Cam{u:u as f64/65536.0,v:v as f64/256.0,alt:(a[1]>>8) as f64/16.0,hor:112.0,head:camh as f64/512.0,roll:0.0}); v+=if f>=STARS {s2} else {s1} as i64; u+=du; let b=((f/96) as usize).min(15); match (f+1)&3 { 0=>{ a[0]=sm(a[0],al[b]*256); a[1]=sm(a[1],a[0]); }, 2=>{ h[0]=sm(h[0],hd[b]*256); h[1]=sm(h[1],h[0]); camh=h[1]>>6; du=(camh*24) as i64; }, _=>{} } }
  out }
const STARS:i32=1168;
// ---------------------------------------------------------------- the renderer, as on the C64
struct Stat{samples:usize,vis:usize,diff:usize,ev:usize,draw:usize,two:usize}
const N2:i32=24*8; const N3:i32=40*8; const ZFAR:i32=64;
fn slices(v:f64)->Vec<i32>{ let v8=(v*8.0).floor() as i32; let mut r=vec![]; let mut w=(v8+120+7)/8; w=(w+3)&!3;
  loop{ let z8=w*8-v8; if z8>ZFAR*8 {break;} r.push(w); w+= if z8<N2 {4} else if w&4!=0 {4} else if z8<N3 {8} else if w&8!=0 {8} else {16}; } r }
const TOL:i32=20;
fn hazef(sh:u8,_h:u8,z:f64)->u8{ [[0,1,2,3,4,5],[0,2,3,3,4,5],[0,3,3,3,4,4]][if z<34.0 {0} else if z<52.0 {1} else {2}][sh as usize] }
/// rows that have just come into use grow out of the ground: the height table of a farther level
fn rise(w:i32,zi:usize)->usize{ if std::env::var("NORISE").is_ok() {return 0;} let s=RISE[(w>>2&3) as usize]; (((zi as i32-s).max(0)+1)>>1) as usize }
const RISE:[i32;4]=[222,83,177,83];
const NFLAT:usize=6;
fn skyline(map:&[u8],t:&Tab,c:&Cam,st:&mut Stat)->Vec<i32>{ render2(map,t,c,st).1 }
fn render(map:&[u8],t:&Tab,c:&Cam,st:&mut Stat)->Vec<Ch>{ render2(map,t,c,st).0 }
fn render2(map:&[u8],t:&Tab,c:&Cam,st:&mut Stat)->(Vec<Ch>,Vec<i32>){
  let mut cell=vec![Ch::Solid(0,0);1000]; let sl=slices(c.v); let v8=(c.v*8.0).floor() as i32;
  let q3=|v:u8|->u8{ [0,1,3,3,3,5][v as usize] }; let mut arr=vec![[0u8;NR];41]; let mut evs:Vec<Vec<(i32,u8,u8)>>=vec![vec![];41];
  // per slice
  let k:Vec<(usize,i32,i64,f64)>=sl.iter().map(|w|{ let zi=zidx(w*8-v8); let z=zof(zi); let base=c.hor as i32+BIAS-((c.alt*16.0).floor()*t.s8[zi] as f64/256.0).floor() as i32; let ch=(c.head*512.0).round() as i64; let far=(*sl.last().unwrap()*8-v8) as i64; let uu=(c.u*256.0).floor() as i64-64*256+ch*32-(0..7).filter(|k|((512-far)>>(6-k))&1==1).map(|k|(ch*4)>>k).sum::<i64>()-ch*(far-(*w*8-v8) as i64)/16; let u0=uu.div_euclid(256); (t.lev[zi] as usize|(t.lev[zi] as usize+rise(*w,zi))<<8,base,((*w as i64).rem_euclid(64)/4)*128+(u0+(*w as i64).div_euclid(64)*SH as i64).rem_euclid(128),z) }).collect();
  for col in 0..41usize{ let rl=(c.roll*(col as f64-20.0)/20.0).round() as i32; let mut e=BIAS; let mut prev=0u8; let mut top=0usize; let mut gap=false; let mut first=true; let mut lastq=0u8;
    for (lev,base,adr,z) in k.iter(){ st.samples+=1; let x=t.off[*lev&255][col] as i64; let q=map[(adr/128*128+(adr%128+x)%128) as usize]; let p=base+rl+if q<32 {0} else {t.proj[*lev>>8][(q&31) as usize] as i32};
      if p<e { gap=!first; continue; } st.vis+=1;
      let code=hazef(q>>5,q&31,*z);
      if code!=prev { st.diff+=1;
        let shore=!first && (code==0)!=(prev==0); let mut ye=e; if shore && !gap { let hs=|q:u8|(q&31) as f64*4.0+2.0; let (tt,x)=if code==0 {(8.0/(8.0+(q&31) as f64),p)} else {let i=((lastq&31)>>1) as f64; let j=((q&31)>>1) as f64; ((2.0*i+1.0)/(2.0*i+1.0+8.0*j+4.0),base+rl-1)}; let tt=(tt*7.0+0.5).floor()/7.0; let x=x.min(e+31).max(e); ye=(e+((x-e) as f64*tt+0.5).floor() as i32).clamp(e,p); let nt=(((ye-BIAS+4)>>3) as usize).min(NR); while top<nt { arr[col][top]=prev; top+=1; } }
        if !first && (gap||shore) && ((q3(code) as i32-q3(prev) as i32).abs()>=4||(code==0)!=(prev==0)) { evs[col].push((ye-BIAS,prev,code)); st.ev+=1; } prev=code; }
      gap=false; first=false; lastq=q; e=p; let nt=(((e-BIAS+4)>>3) as usize).min(NR); while top<nt { arr[col][top]=code; top+=1; } }
    evs[col].push((e-BIAS,prev,0)); }

  if std::env::var("EV").is_ok() { let q:usize=std::env::var("EV").unwrap().parse().unwrap(); println!("ev {}: {:?}\nev {}: {:?}",q,evs[q],q+1,evs[q+1]); }
  for col in 0..40usize{ for r in 0..NR{ cell[(24-r)*40+col]=Ch::Solid(arr[col][r],arr[col+1][r]); }
    let (el,er)=(&evs[col],&evs[col+1]); let (mut i,mut j)=(0,0);
    loop{ let (li,rj)=(i+1==el.len(),j+1==er.len()); let (a,b)=(el[i],er[j]); let sky=li&&rj;
      if !sky && (li||(!rj && b.0+TOL<a.0)) {j+=1;continue;} if !sky && (rj||a.0+TOL<b.0) {i+=1;continue;}
      if !sky && (a.1==0)!=(b.1==0) { if a.0<b.0 {i+=1} else {j+=1}; continue; }
      let (fa,bb)=if sky && a.1==0 {(q3(b.1),0)} else {(q3(a.1),q3(a.2))}; let bb=if fa*bb!=0 && (fa as i32-bb as i32).abs()<4 {fa} else {bb};
      if fa!=bb { st.draw+=1; let (hl,hr)=(a.0,b.0); let (rl,rr)=(hl>>3,hr>>3); let (r0,r1)=(rl.min(rr),rl.max(rr)); let sub=|h:i32|(((h&7)*3)/8) as u8; if r1>r0 {st.two+=1;}
        { for r in r0..=r1{ if r<0||r>=NR as i32 {continue;}
          let sh=if rl==rr {sub(hl)*3+sub(hr)} else if r>r0&&r<r1 { if rr>rl {21} else {22} } else if rr>rl { if r==r0 {9+sub(hl)} else {15+sub(hr)} } else { if r==r0 {12+sub(hr)} else {18+sub(hl)} };
          cell[(24-r) as usize*40+col]=Ch::Edge(fa,bb,sh); } } }
      if sky {break;} i+=1; j+=1; } }
  let sky=evs.iter().map(|e|e.last().unwrap().0).collect(); (cell,sky) }
// ---------------------------------------------------------------- picture
// ---------------------------------------------------------------- sprites (hires, 24x21)
type Spr=[[bool;24];21];
fn dith(v:f64,x:usize,y:usize)->bool{ v*16.0>BAY[y&3][x&3] }
fn range()->Vec<Spr>{ let mut o=vec![[[false;24];21];8]; let n=192; let hh:Vec<f64>=(0..n).map(|i|{ let x=i as f64/n as f64; let mut v=0.0; let mut am=1.0; for o in 0..4{ let f=5<<o; let r=1.0-(noise(x*f as f64,0.37,f as i64,1<<o,70+o as i64)*2.0).abs(); v+=am*r; am*=0.42; } v }).collect();
  let mx=hh.iter().cloned().fold(0.0,f64::max); let mn=hh.iter().cloned().fold(9.0,f64::min);
  let h:Vec<f64>=hh.iter().map(|v|7.0+14.0*((v-mn)/(mx-mn)).powf(1.3)).collect();
  for i in 0..n{ let sl=h[(i+2)%n]-h[(i+n-2)%n]; for y in 0..21{ let d=h[i]-(20-y) as f64; if d<=0.0 {continue;} let mut v= if sl>0.4 {0.5} else {1.0}; let up=20-y; if up<6 { v=v*(up as f64+1.0)/7.0; } if dith(v,i%24,y) { o[i/24][y][i%24]=true; } } } o }
fn disc(r:f64)->Vec<Spr>{ let mut o=vec![[[false;24];21];4]; for y in 0..42{ for x in 0..48{ let (dx,dy)=(x as f64-23.5,y as f64-20.5); if dx*dx+dy*dy<r*r { o[y/21*2+x/24][y%21][x%24]=true; } } } o }
fn craters()->Vec<Spr>{ let mut o=vec![[[false;24];21];4]; for y in 0..42{ for x in 0..48{ let (dx,dy)=(x as f64-23.5,y as f64-20.5); let q=(dx*dx+dy*dy).sqrt(); if q>=18.5 {continue;} let mut v:f64=((q-14.0)/9.0).max(0.0)*if dx-dy*0.3>0.0 {1.0} else {0.2}; for (a,b,c) in [(-6.0,-5.0,6.5),(5.0,-8.0,4.0),(6.0,4.0,5.5),(-4.0,8.0,4.0),(-11.0,3.0,3.0)] { let e=((dx-a as f64).powi(2)+(dy-b as f64).powi(2)).sqrt(); if e<c {v=v.max(0.65*(1.0-e/c)+0.2);} } if dith(v,x,y) { o[y/21*2+x/24][y%21][x%24]=true; } } } o }
fn clouds()->Vec<Spr>{ let mut o=vec![[[false;24];21];3]; let bl:[&[(f64,f64,f64)];2]=[&[(14.0,13.0,6.0),(22.0,9.0,7.5),(31.0,11.0,6.5),(38.0,14.0,4.5),(8.0,15.0,3.5)],&[(9.0,14.0,4.0),(14.0,12.0,4.5),(18.0,14.5,3.0),(4.5,15.5,2.0)]];
  for (k,b) in bl.iter().enumerate(){ let w=if k==0 {48} else {24}; for y in 0..21{ for x in 0..w{ if y>17 {continue;} let mut v:f64=0.0; for (a,c,r) in b.iter(){ let d=(((x as f64-a)/1.0).powi(2)+((y as f64-c)*1.25).powi(2)).sqrt()/r; v=v.max(1.35*(1.0-d*d*0.75)); } let shade=if y>12 {1.0-(y as f64-12.0)*0.13} else {1.0}; if v>0.0 && dith((v*shade).min(1.0),x,y) { o[k*2+x/24][y][x%24]=true; } } } } o }
fn picture(cell:&[Ch],c:&Cam,m:&Mood,t:i32)->Vec<u8>{ let mut fb=vec![0u8;384*272]; let mut spr=vec![255u8;384*272];
  let hory=200-c.hor as i32; let scroll=(c.head*F) as i32;
  let put=|spr:&mut Vec<u8>,s:&Spr,x0:i32,y0:i32,ex:i32,col:u8|{ for y in 0..21{ for x in 0..24{ if s[y][x] { for q in 0..ex{ let (xx,yy)=(x0+x as i32*ex+q,y0+y as i32); if xx>=0&&xx<320&&yy>=0&&yy<200 { spr[(yy as usize+36)*384+xx as usize+32]=col; } } } } } };
  let cl=clouds(); for (i,(x,y)) in [(40,18),(170,30),(265,12)].iter().enumerate(){ let x=(x-scroll+t/6*(1+i as i32)/2+48+t*0).rem_euclid(400)-48; let k=if i==1{(2,1)}else{(0,2)}; if !m.stars { for q in 0..k.1 { put(&mut spr,&cl[k.0+q],x+q as i32*48,y+0,2,m.cloud); } } }
  let di=disc(18.5); let cr=craters(); for i in 0..4{ let (x,y)=(m.disc.0+(i as i32&1)*24,m.disc.1+(i as i32>>1)*21); put(&mut spr,&di[i],x,y,1,m.disc.2); if m.stars {put(&mut spr,&cr[i],x,y,1,m.disc.3);} }
  let rg=range(); for i in 0..8{ let x=(i as i32*48-scroll).rem_euclid(384); for x in [x,x-384]{ put(&mut spr,&rg[i],x,hory-6,2,m.range); } }
  let mut stars=std::collections::HashMap::new(); if m.stars { for i in 0..34{ let c=(hash(i,1,5)*40.0) as usize; let r=(hash(i,2,5)*8.0) as usize; stars.insert(r*40+c,((hash(i,3,5)*4.0) as usize,(hash(i,4,5)*8.0) as usize,[1u8,3,6,1][(i&3) as usize])); } }
  for y in 0..200usize{ let r=y/8; let hi=r<13; let h=|s:&Vec<u8>,r:usize|s[r];
    let sr=r; let rc=[h(&m.a,sr),h(&m.b,sr),h(&m.c,sr),h(&m.d,r)];
    for x in (0..320usize).step_by(2){ let b=if r<9 { match m.d[r] {0xf3=>0,k=>sky4((k as usize-0xf4)*8+(y&7),(x&7)/2)} } else if !hi && cell[r*40+x/8]==Ch::Solid(0,0) { let q=if x&8==0 {y&7} else {(y&7)+3}; if (q&7==1&&(x&7)<4)||(q==6&&(x&7)/2==2) {1} else {0} } else {chpix(cell[r*40+x/8],(x&7)/2,y&7,hi)}; let i=(y+36)*384+x+32;
      for q in 0..2{ let mut col=rc[b as usize]; if (b==0||(b==1&&hi)) && spr[i+q]!=255 {col=spr[i+q];} fb[i+q]=col; }
      if let Some(s)=stars.get(&(r*40+x/8)) { if r<9 && s.0==(x&7)/2 && s.1==(y&7) && spr[i]==255 { fb[i]=s.2; fb[i+1]=s.2; } } } } fb }
/// how good is the picture (higher is better)
fn rate(map:&[u8],t:&Tab,c:&Cam,old:&mut Vec<i32>,pr:bool)->f64{ let mut st=Stat{samples:0,vis:0,diff:0,ev:0,draw:0,two:0}; let (cell,sky)=render2(map,t,c,&mut st);
  let wat=|r:usize,x:usize|matches!(cell[r*40+x],Ch::Solid(0,0)); let frac=|a:usize,b:usize|(a..b).map(|r|(0..40).filter(|x|wat(r,*x)).count()).sum::<usize>() as f64/((b-a)*40) as f64;
  let near=frac(18,25); let mid=frac(13,18); let hill=1.0-frac(11,12); let peak=1.0-frac(10,11);
  let dark=|r:usize,x:usize|matches!(cell[r*40+x],Ch::Solid(a,b) if a>0&&b>0&&a<=2&&b<=2);
  let mut wall=0.0; let mut seam=0.0; for x in 0..40{ let mut r=24; while r>9 && matches!(cell[r*40+x],Ch::Solid(a,b) if a>0&&b>0) {r-=1;} if r<=12 {wall+=1.0;} if dark(12,x)&&dark(13,x)&&dark(14,x) {seam+=1.0;} }
  let jump=(0..41).filter(|i|(sky[*i]-old[*i]).abs()>=10).count() as f64; *old=sky;
  let cost=(17800+st.samples*26+st.vis*25+st.diff*35+st.ev*80+st.draw*90+st.two*50) as f64;
  let q=1.0-(near-0.6).abs()*1.1-(mid-0.45).abs()*0.6-(wall/40.0)*1.8-(seam/40.0)*2.0-(hill-0.45).abs()*0.5-(peak-0.15).abs()*0.5-(jump/40.0)*0.8-((cost-46000.0)/10000.0).max(0.0)*CW.with(|c|c.get());
  if pr {println!("near {:.2} mid {:.2} hill {:.2} peak {:.2} wall {:.2} seam {:.2} jump {} cost {:.0}  -> {:.2}",near,mid,hill,peak,wall/40.0,seam/40.0,jump,cost,q);} q }
thread_local!{ static CW:std::cell::Cell<f64>=std::cell::Cell::new(0.7); }
fn total(map:&[u8],t:&Tab,p:&[Cam],step:usize)->f64{ let mut old=vec![0;41]; let mut v=vec![]; for f in (24..1440).step_by(step){ CW.with(|c|c.set(if f>=860&&f<1050 {2.0} else {0.7})); if f>=3 { rate(map,t,&p[f-3],&mut old,false); } v.push(rate(map,t,&p[f],&mut old,false)); } let n=v.len() as f64; let av=v.iter().sum::<f64>()/n; let mut s=v.clone(); s.sort_by(|a,b|a.partial_cmp(b).unwrap()); let lo=s[..s.len()/5].iter().sum::<f64>()/(s.len()/5) as f64; av+lo*0.7 }
fn opt(map:&[u8],t:&Tab,rounds:usize,seed:u64){ let mut r=seed.wrapping_mul(0x9E3779B97F4A7C15)|1; let mut rnd=move |n:i32|->i32{ r^=r<<13; r^=r>>7; r^=r<<17; ((r>>20)%n as u64) as i32 };
  let go=|s:&(i32,i32,Vec<i32>,Vec<i32>),st:usize|total(map,t,&fly(1440,s.0 as i64*65536,s.1 as i64*256,s.2[0],&s.2,&s.3,SPA,SPB),st);
  let mut best:Vec<(f64,(i32,i32,Vec<i32>,Vec<i32>))>=vec![];
  for _ in 0..rounds{ let al:Vec<i32>=(0..16).map(|i|if i==15 {204} else {150+rnd(4)*8}).collect(); let hd:Vec<i32>=(0..16).map(|i|if i==0||i==15 {0} else {(rnd(9)-4)*12}).collect(); let s=(rnd(32)*4,rnd(32)*8,al,hd); best.push((go(&s,48),s)); }
  best.sort_by(|a,b|b.0.partial_cmp(&a.0).unwrap()); best.truncate(6);
  for b in best.iter_mut(){ b.0=go(&b.1,24); for k in 0..rounds/2{ let mut s=b.1.clone(); for _ in 0..1+rnd(2){ match rnd(9){0=>s.0=(s.0+rnd(17)-8).rem_euclid(128),1=>s.1=(s.1+rnd(33)-16).rem_euclid(256), 8=>{let i=2+rnd(12) as usize; let d=(rnd(9)-4)*4; for q in 0..2 {s.3[i+q]=(s.3[i+q]+d).clamp(-48,48);}},2|3=>{let i=rnd(15) as usize; s.2[i]=(s.2[i]+(rnd(7)-3)*4).clamp(140,192);},_=>{let i=1+rnd(14) as usize; s.3[i]=(s.3[i]+(rnd(9)-4)*4).clamp(-48,48);}} } let q=go(&s,24); if q>b.0 {*b=(q,s);} } }
  best.sort_by(|a,b|b.0.partial_cmp(&a.0).unwrap()); for b in best.iter().take(3){ println!("{:.3} U {} V {}\ns_alt:  .byte {}\ns_head: .byte {}",b.0,b.1.0,b.1.1,b.1.2.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(","),b.1.3.iter().map(|x|x.to_string()).collect::<Vec<_>>().join(",")); } }
const SPA:i32=41; const SPB:i32=56;
fn main(){ let a:Vec<String>=std::env::args().collect(); let seed:i64=std::env::var("SEED").ok().map(|s|s.parse().unwrap()).unwrap_or(61);
  let g=control(seed); let (map,_h)=build_map(&g); let t=tables(); let t2=tables();
  match a[1].as_str(){
   "rate"=>{ let p=path(1440,None); let mut o=vec![0;41]; for f in (24..1440).step_by(48){ rate(&map,&t,&p[f-3],&mut o,false); print!("{:5} ",f); rate(&map,&t,&p[f],&mut o,true); } println!("total {:.3}",total(&map,&t,&p,24)); }
   "cost"=>{ let p=path(1440,None); let w:usize=a.get(2).map(|x|x.parse().unwrap()).unwrap_or(96); for q in (0..1440).step_by(w){ let mut st=Stat{samples:0,vis:0,diff:0,ev:0,draw:0,two:0}; let mut n=0; for f in (q..(q+w).min(1440)).step_by(6){ render(&map,&t,&p[f],&mut st); n+=1; } let k=|x:usize|x as f64/n as f64; println!("{} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",q,k(st.samples),k(st.vis),k(st.diff),k(st.ev),k(st.draw),k(st.two)); } }
   "pop"=>{ let p=path(1440,None); let mut st=Stat{samples:0,vis:0,diff:0,ev:0,draw:0,two:0}; let mut old=vec![0i32;41]; let mut h=[0usize;5]; let mut worst=vec![]; let mut n=0; for t in (30..1430).step_by(3){ let e=skyline(&map,&t2,&p[t],&mut st); let mut c=0; for i in 0..41{ let d=(e[i]-old[i]).abs(); h[if d<3 {0} else if d<6 {1} else if d<10 {2} else if d<16 {3} else {4}]+=1; if d>=10 {c+=1;} } if t>30 && c>4 {worst.push((c,t));} old=e; n+=1; } worst.sort(); worst.reverse(); println!("jumps <3 {} <6 {} <10 {} <16 {} more {}   worst (columns, frame) {:?}",h[0],h[1],h[2],h[3],h[4],&worst[..worst.len().min(12)]); println!("samples {} vis {} diff {} ev {} draw {} two {}",st.samples/n,st.vis/n,st.diff/n,st.ev/n,st.draw/n,st.two/n); }
   "map"=>{ let mut px=vec![]; for v in 0..MV*8{for u in 0..MU*8{ let q=map[(v/8)*MU+u/8]; let s=(q>>5) as i32*45; let h=(q&31) as i32*8; px.extend(if q>>5==0 {[40,60,200]} else {[s as u8,((s*2+h)/3) as u8,h as u8]}); }} std::fs::write(&a[2],png(MU*8,MV*8,&px,None)).unwrap(); }
   "sim"=>{ let ts:Vec<i32>=if a[3].contains(':'){ let v:Vec<i32>=a[3].split(':').map(|x|x.parse().unwrap()).collect(); (0..v[2]).map(|i|v[0]+i*v[1]).collect()} else {a[3].split(',').map(|x|x.parse().unwrap()).collect()};
     let ms=moods(); let cols=std::env::var("COLS").map(|s|s.parse().unwrap()).unwrap_or(3).min(ts.len()); let rw=(ts.len()+cols-1)/cols; let mut sheet=vec![11u8;384*cols*272*rw]; let mut st=Stat{samples:0,vis:0,diff:0,ev:0,draw:0,two:0};
     for (i,f) in ts.iter().enumerate(){ let c=cam(*f); let mi=std::env::var("MOOD").ok().map(|s|s.parse().unwrap()).unwrap_or(((*f+20).max(0)/384) as usize).min(3); let cell=render(&map,&t,&c,&mut st); let fb=picture(&cell,&c,&ms[mi],*f);
       let (sx,sy)=((i%cols)*384,(i/cols)*272); for y in 0..272{ for x in 0..384{ sheet[(sy+y)*384*cols+sx+x]=fb[y*384+x]; } } }
     let n=ts.len(); println!("per picture: samples {} visible {} shade changes {} events {} edges {} two-row {}",st.samples/n,st.vis/n,st.diff/n,st.ev/n,st.draw/n,st.two/n);
     if std::env::var("Z").is_ok() { let c2=2.min(ts.len()); let r2=(ts.len()+c2-1)/c2; let (w,h)=(650*c2,410*r2); let mut o=vec![11u8;w*h]; for i in 0..ts.len(){ let (sx,sy)=((i%cols)*384+32,(i/cols)*272+36); let (dx,dy)=((i%c2)*650,(i/c2)*410); for y in 0..400{ for x in 0..640{ o[(dy+y)*w+dx+x]=sheet[(sy+y/2)*384*cols+sx+x/2]; } } } std::fs::write(&a[2],png(w,h,&o,Some(&PAL))).unwrap(); } else { std::fs::write(&a[2],png(384*cols,272*rw,&sheet,Some(&PAL))).unwrap(); } }
   "data"=>{ { let mut r=map.clone(); for p in &t.proj {r.extend(p);} for o in &t.off {r.extend(o);} r.extend(&t.s8); r.extend(&t.lev); std::fs::write("out/voxelc_rf.bin",&r).unwrap(); } let dir="src/voxelc/data/"; let w=|n:&str,d:&[u8]|{ std::fs::write(format!("{}{}",dir,n),d).unwrap(); println!("{:12} {}",n,d.len()); };
     // control points: heights 0..62 even -> residuals of a planar predictor
     let mut res=vec![]; for j in 0..GV{ for i in 0..GU{ let at=|i:i32,j:i32|->i32{ if j<0||i<0 {0} else {g[j as usize*GU+i as usize] as i32} }; let (a,b)=(i as i32,j as i32); let p=if j==0 {at(a-1,b)} else if i==0 {at(a,b-1)} else {(at(a-1,b)+at(a,b-1)*2-at(a-1,b-1)).clamp(-999,999)-at(a,b-1)+0*b}; let p=if i>0&&j>0 {at(a-1,b)+at(a,b-1)-at(a-1,b-1)} else {p}; res.push((g[j*GU+i] as i32-p) as i8 as u8); } }
     let mut g2=control(seed); let code=dpcm(&mut g2); assert!(g2==g); let nib:Vec<u8>=code.chunks(2).map(|c|c[0]|c[1]<<4).collect(); w("ctl.bin",&nib); let mut hist=std::collections::BTreeMap::new(); for r in &res{*hist.entry(*r as i8).or_insert(0)+=1;} println!("{:?}",hist);
     let (lo,_,tab)=charset(false); let (h2,_,_)=charset(true); let mut chk=lo.clone(); chk.extend(&h2); chk.extend(&tab); std::fs::write("src/voxelc/data/../../../out/voxelc_ch.bin",&chk).unwrap();
     let mut at=vec![]; for s in 0..21{ for y in 0..8{ let mut b=0u8; for x in 0..4{ b=b*4+if inside(s,x,y){3}else{0}; } at.push(b); } } at.extend([0xf0u8;8]); for l in 0..32{ at.push((0..4).fold(0u8,|b,x|b*4+sky4(l,x))); } w("masks.bin",&at);
     let sp=|v:&[Spr]|->Vec<u8>{ let mut o=vec![]; for s in v{ for y in 0..21{ for b in 0..3{ let mut q=0u8; for x in 0..8{ q=q*2+s[y][b*8+x] as u8; } o.push(q); } } o.push(0); } o };
     let mut s=sp(&range()); s.extend(sp(&disc(18.5))); s.extend(sp(&craters())); s.extend(sp(&clouds())); w("spr.bin",&s); }
   "opt"=>opt(&map,&t,a.get(2).map(|x|x.parse().unwrap()).unwrap_or(200),a.get(3).map(|x|x.parse().unwrap()).unwrap_or(1)),
   "search"=>{ // best start of the flight: enough water, hills at all distances, no walls right in front
     let mut best:Vec<(f64,i32,i32)>=vec![]; for u0 in (0..128).step_by(4){ for v0 in (0..256).step_by(8){ let p=path(1440,Some((u0,v0))); let mut sc=0.0; let mut worst=9.0f64; let mut n=0.0; for t in (24..1440).step_by(48){ let c=&p[t]; let mut st=Stat{samples:0,vis:0,diff:0,ev:0,draw:0,two:0}; let cell=render(&map,&t2,c,&mut st);
       let w=(13..25).map(|r|(0..40).filter(|x|matches!(cell[r*40+x],Ch::Solid(0,0))).count()).sum::<usize>() as f64/480.0; let hill=(0..40).filter(|x|!matches!(cell[10*40+x],Ch::Solid(0,0))).count() as f64/40.0;
       let mut wall=0.0; for x in 0..40{ let b=match cell[24*40+x]{Ch::Solid(l,_)=>l,_=>0}; if b>0 { let mut r=24; while r>9 { match cell[r*40+x]{Ch::Solid(l,q) if l>0&&q>0 => {r-=1;}, _=>break} } if r<=13 {wall+=1.0;} } } let wall=wall/40.0;
       let q=1.0-(w-0.34).abs()*1.8-wall*1.6-(hill-0.12f64).abs()*0.8+(st.ev as f64/60.0).min(1.0)*0.5; sc+=q; worst=worst.min(q); n+=1.0; } best.push((sc/n+worst*0.15,u0,v0)); } }
     best.sort_by(|a,b|b.0.partial_cmp(&a.0).unwrap()); for b in best.iter().take(12){ println!("{:.3} u {} v {}",b.0,b.1,b.2); } }
   "cmp"=>{ // gen cmp ram.bin screenaddr u v alt : compare a screen in a C64 RAM dump with the simulator, cell by cell (as pixels)
     let ram=std::fs::read(&a[2]).unwrap(); let sa=usize::from_str_radix(&a[3],16).unwrap(); let f=|i:usize|a[i].parse::<f64>().unwrap(); let c=Cam{u:f(4),v:f(5),alt:f(6),hor:112.0,head:if a.len()>7 {f(7)} else {0.0},roll:0.0};
     let mut st=Stat{samples:0,vis:0,diff:0,ev:0,draw:0,two:0}; let cell=render(&map,&t,&c,&mut st); let mut bad=0; { let sl=slices(c.v); let v8=(c.v*8.0).floor() as i32; for w in sl.iter() { let zi=zidx(w*8-v8); let z=zof(zi); println!("w {} z8 {} zi {} lev {:x} base {} u0 {}",w,w*8-v8,zi,t.lev[zi]+0xa8,(c.hor-(c.alt*t.s8[zi] as f64/16.0)).round() as i32+BIAS,((c.u+c.head*z).floor() as i64-64).rem_euclid(128)); } }
     for r in 9..25{ let mut l=String::new(); for x in 0..40{ let cs=0x5000; let n=ram[sa+r*40+x] as usize; let n=if n==0x40 {0} else {n}; let mut ok=true; for y in 0..8{ let mut b=0u8; for q in 0..4{ b=b*4+chpix(cell[r*40+x],q,y,false); } if (if n==0 {0} else {ram[cs+n*8+y]})!=b {ok=false;} } l.push(if ok {if let Ch::Edge(..)=cell[r*40+x] {'e'} else {'.'}} else {bad+=1; if let Ch::Edge(..)=cell[r*40+x] {'E'} else {'#'}}); } println!("{:2} {}",r,l); }
     if std::env::var("DC").is_ok() { let q:Vec<usize>=std::env::var("DC").unwrap().split(',').map(|x|x.parse().unwrap()).collect(); for r in q[0]..q[1] { for x in q[2]..q[3] { print!(" {}",match cell[r*40+x]{Ch::Solid(a,b)=>format!("[{} {}   ]",a,b),Ch::Edge(a,b,s)=>format!("<{}/{}:{:2}>",a,b,s)}); } println!(); } } println!("bad cells {}",bad); for r in 9..25{ for x in 0..40{ let n=ram[sa+r*40+x] as usize; let n=if n==0x40 {0} else {n}; let mut ok=true; for y in 0..8{ let mut b=0u8; for q in 0..4{ b=b*4+chpix(cell[r*40+x],q,y,false); } if (if n==0 {0} else {ram[0x5000+n*8+y]})!=b {ok=false;} } if !ok && {bad-=1; bad>=0} { println!("r{} c{} c64 {:02x} sim {:?}",r,x,n,match cell[r*40+x]{Ch::Solid(a,b)=>(0,a,b,0),Ch::Edge(a,b,s)=>(1,a,b,s)}); } } } }
   _=>{} } }
// Tiny PNG writer (indexed or RGB, fixed-Huffman deflate with run matching) and contact sheets.

fn crc(d: &[u8]) -> u32 {
    let mut c = !0u32;
    for b in d {
        c ^= *b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb88320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

struct Bits {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}
impl Bits {
    fn put(&mut self, v: u32, n: u32) {
        self.acc |= v << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    fn code(&mut self, v: u32, n: u32) {
        let mut r = 0;
        for i in 0..n {
            r |= ((v >> i) & 1) << (n - 1 - i);
        }
        self.put(r, n);
    }
    fn sym(&mut self, s: u32) {
        match s {
            0..=143 => self.code(0x30 + s, 8),
            144..=255 => self.code(0x190 + s - 144, 9),
            256..=279 => self.code(s - 256, 7),
            _ => self.code(0xc0 + s - 280, 8),
        }
    }
}

// matches only at distance 1 (runs) and `row` (previous scanline)
fn deflate(d: &[u8], row: usize) -> Vec<u8> {
    let mut b = Bits { out: vec![0x78, 1], acc: 0, n: 0 };
    b.put(1, 1);
    b.put(1, 2);
    const LB: [u32; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
    const LE: [u32; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
    const DB: [u32; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    const DE: [u32; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
    let mut i = 0;
    while i < d.len() {
        let mut best = (0usize, 0usize);
        for dist in [1usize, 2, row, row * 2, row * 8] {
            if dist <= i && dist <= 32768 {
                let mut l = 0;
                while l < 258 && i + l < d.len() && d[i + l] == d[i + l - dist] {
                    l += 1;
                }
                if l > best.0 {
                    best = (l, dist);
                }
            }
        }
        if best.0 >= 3 {
            let (l, dist) = (best.0 as u32, best.1 as u32);
            let k = (0..29).rev().find(|&k| LB[k] <= l).unwrap();
            b.sym(257 + k as u32);
            b.put(l - LB[k], LE[k]);
            let k = (0..30).rev().find(|&k| DB[k] <= dist).unwrap();
            b.code(k as u32, 5);
            b.put(dist - DB[k], DE[k]);
            i += best.0;
        } else {
            b.sym(d[i] as u32);
            i += 1;
        }
    }
    b.sym(256);
    b.put(0, 7);
    let (mut a, mut c) = (1u32, 0u32);
    for x in d {
        a = (a + *x as u32) % 65521;
        c = (c + a) % 65521;
    }
    b.out.extend(((c << 16) | a).to_be_bytes());
    b.out
}

pub fn png(w: usize, h: usize, px: &[u8], pal: Option<&[[u8; 3]]>) -> Vec<u8> {
    let bpp = if pal.is_some() { 1 } else { 3 };
    let mut raw = Vec::with_capacity((w * bpp + 1) * h);
    for y in 0..h {
        raw.push(0);
        raw.extend_from_slice(&px[y * w * bpp..(y + 1) * w * bpp]);
    }
    let mut out = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    let mut chunk = |t: &[u8], d: &[u8]| {
        out.extend((d.len() as u32).to_be_bytes());
        let mut c = t.to_vec();
        c.extend_from_slice(d);
        out.extend_from_slice(&c);
        out.extend(crc(&c).to_be_bytes());
    };
    let mut ih = vec![];
    ih.extend((w as u32).to_be_bytes());
    ih.extend((h as u32).to_be_bytes());
    ih.extend([8, if pal.is_some() { 3 } else { 2 }, 0, 0, 0]);
    chunk(b"IHDR", &ih);
    if let Some(p) = pal {
        let v: Vec<u8> = p.iter().flat_map(|c| c.iter().copied()).collect();
        chunk(b"PLTE", &v);
    }
    chunk(b"IDAT", &deflate(&raw, w * bpp + 1));
    chunk(b"IEND", &[]);
    out
}


