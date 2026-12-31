import * as T from "three";
import {OrbitControls} from "./OrbitControls.js";
import {RoomEnvironment} from "./RoomEnvironment.js";
const $=id=>document.getElementById(id);
const renderer=new T.WebGLRenderer({antialias:true,alpha:true,preserveDrawingBuffer:true});
renderer.setPixelRatio(Math.min(1.6,devicePixelRatio));
const canvas=renderer.domElement;
const stage=$("stage");stage.appendChild(canvas);
const scene=new T.Scene(),camera=new T.PerspectiveCamera(38,1,.05,10000),controls=new OrbitControls(camera,canvas);
camera.position.set(13,10,19);
const pm=new T.PMREMGenerator(renderer),room=new RoomEnvironment();
scene.environment=pm.fromScene(room,.05).texture;room.dispose();pm.dispose();
scene.environmentIntensity=.65;
const sun=new T.DirectionalLight(0xfff3de,2.1);sun.position.set(6,12,8);
scene.add(sun,new T.HemisphereLight(0xd0ebff,0x8994ac,1.05));
const world=new T.Group();world.scale.z=-1;scene.add(world);
let grid=new T.GridHelper(100,50,0x939397,0x79797c);
grid.material.transparent=true;grid.material.opacity=.28;scene.add(grid);

const compass=$("axis").firstElementChild;
let tween=null,need=0;
function draw(){
 renderer.render(scene,camera);
 const q=camera.quaternion.clone().invert();
 compass.innerHTML=["X","Y","Z"].map((label,i)=>{
 const v=new T.Vector3().setComponent(i,i===2?-1:1).applyQuaternion(q);
 const x=v.x*30,y=-v.y*30,color=["#e58b83","#a4d3a0","#8eafe0"][i];
 return '<g><line x2="'+x+'" y2="'+y+'" stroke="'+color+'" stroke-width="1.5"/><circle cx="'+x+'" cy="'+y+'" r="8" fill="#262629" stroke="'+color+'"/><text x="'+x+'" y="'+(y+3)+'" fill="'+color+'" font-size="9" text-anchor="middle">'+label+'</text></g>';
 }).join("");
}
const motion=!matchMedia("(prefers-reduced-motion: reduce)").matches;
controls.enableDamping=motion;controls.dampingFactor=.16;
function tick(now){
 need=0;
 if(tween){
 const {at,start,end,from,to}=tween;
 const v=Math.max(0,Math.min(1,(now-at)/440)),f=v*v*(3-2*v);
 controls.target.lerpVectors(from,to,f);
 camera.position.lerpVectors(start,end,f);
 if(v===1)tween=null;
 }
 if(controls.update()||tween)animate();
}
function animate(){if(!need)need=requestAnimationFrame(tick)}
controls.addEventListener("change",()=>{draw();animate()});
controls.addEventListener("start",()=>{tween=null;animate()});
function resize(){
 if(!stage.clientWidth||!stage.clientHeight)return;
 camera.aspect=stage.clientWidth/stage.clientHeight;camera.updateProjectionMatrix();
 renderer.setSize(stage.clientWidth,stage.clientHeight,false);draw();
}
new ResizeObserver(resize).observe(stage);resize();

const cache=new Map(),painted=new Map(),base="/models/";
const box=new T.BoxGeometry(),mat=new T.MeshStandardMaterial({vertexColors:true,metalness:.12,roughness:.48,side:T.DoubleSide});
function accent(color){
 const m=mat.clone();m.emissive.setHex(color);return m;
}
const sel=accent(0xc25416),multi=accent(0x743c1c),gold=accent(0x1d6db2);
const fallback={g:box,rgba:new Uint8Array(box.attributes.position.count*4)};
for(let i=3;i<fallback.rgba.length;i+=4)fallback.rgba[i]=1;
let byWeld=false;
function displayColors(value){
 byWeld=value;
 for(const group of groups.values())for(const mesh of group.children)mesh.geometry=mesh.userData.geometry(value);
 draw();
}
let index={};
try{index=(await (await fetch(base+"index.json")).json()).blocks}catch{}
async function read(key){
 if(!cache.has(key))cache.set(key,(async()=>{
  try{
   const buf=await (await fetch(base+key+".bin")).arrayBuffer(),h=new Uint32Array(buf,0,3);
   if(h[0]!==0x314d5754)return null;
   const n=h[1],g=new T.BufferGeometry();
   g.setAttribute("position",new T.BufferAttribute(new Float32Array(buf,12,n*3),3));
   g.setAttribute("normal",new T.BufferAttribute(new Float32Array(buf,12+12*n,n*3),3));
   g.setIndex(new T.BufferAttribute(new Uint32Array(buf,12+28*n,h[2]),1));
   g.scale(4,4,4);
   return {g,rgba:new Uint8Array(buf,12+24*n,4*n)};
  }catch{return null}
 })());
 return cache.get(key);
}
function tint(key,data,c,d,welds){
 const name=[key,c,d,welds].join(":");if(painted.has(name))return painted.get(name);
 const g=new T.BufferGeometry(),a=data.rgba;
 g.setIndex(data.g.index);
 for(const k of ["position","normal"])g.setAttribute(k,data.g.attributes[k]);
 const slots=[welds?new T.Color(c).multiplyScalar(.52):null,new T.Color(c),new T.Color(d)],tmp=new T.Color(),cols=new Float32Array(a.length*.75);
 for(let i=0;i<a.length;i+=4){
  const rgb=slots[a[i+3]]||tmp.setRGB(a[i]/255,a[i+1]/255,a[i+2]/255,T.SRGBColorSpace);
  for(let k=0;k<3;k++)cols[i*.75+k]= .006+.994*[rgb.r,rgb.g,rgb.b][k];
 }
 g.setAttribute("color",new T.BufferAttribute(cols,3));painted.set(name,g);return g;
}
const V=T.Vector3,transform=({m,p})=>new T.Matrix4().set(...m.slice(0,3),p[0],...m.slice(3,6),p[1],...m.slice(6),p[2],0,0,0,1);
let selected={},groups=new Map(),generation=0,loaded=false;
const wire=new T.LineSegments(new T.BufferGeometry(),new T.LineDashedMaterial({color:0xffb77e,dashSize:.42,gapSize:.22,depthTest:false,transparent:true}));
wire.renderOrder=10;scene.add(wire);
function center(group){return new T.Box3().setFromObject(group).getCenter(new V())}
function highlight(){
 const {id,pin,links=[],ids=[]}=selected;const picks=new Set(ids);
 for(const [key,group] of groups)for(const mesh of group.children)mesh.material=key===id?sel:picks.has(key)?multi:key===pin?gold:mesh.userData.normal;
 const points=[];
 if(groups.has(id))for(const other of links)if(groups.has(other))points.push(center(groups.get(id)),center(groups.get(other)));
 wire.geometry.dispose();wire.geometry=new T.BufferGeometry().setFromPoints(points);wire.visible=points.length>0;
 if(wire.visible)wire.computeLineDistances();draw();
}
function frame(obj=world,dir=new V(1,.62,1.25),ease=true){
 const start=camera.position.clone(),from=controls.target.clone();
 if(!obj||!obj.children.length)return;
 const bounds=new T.Box3().setFromObject(obj);
 bounds.getCenter(controls.target);
 dir.normalize();
 const right=new V().crossVectors(camera.up,dir).normalize(),up=new V().crossVectors(dir,right);
 const tan=Math.tan(Math.PI*camera.fov/360);
 let dist=1;
 obj.traverse(mesh=>{
  if(!mesh.isMesh)return;
  if(!mesh.geometry.boundingBox)mesh.geometry.computeBoundingBox();
  const {min,max}=mesh.geometry.boundingBox;
  for(const x of [min.x,max.x])for(const y of [min.y,max.y])for(const z of [min.z,max.z]){
   const q=new V(x,y,z).applyMatrix4(mesh.matrixWorld).sub(controls.target);
   dist=Math.max(dist,q.dot(dir)+Math.max(Math.abs(q.dot(right))/(camera.aspect*.85),Math.abs(q.dot(up))/.71)/tan);
  }
 });
 camera.position.copy(controls.target).addScaledVector(dir.normalize(),dist);
 camera.far=Math.max(10000,dist*10);camera.updateProjectionMatrix();tween=null;if(ease&&motion){tween={start,from,end:camera.position.clone(),to:controls.target.clone(),at:performance.now()};camera.position.copy(start);controls.target.copy(from);animate()}controls.update();draw();
}
async function load({blocks,palette,fit,welds}){
 const token=++generation;
 $("blank").hidden=true;$("info").textContent="Loading "+blocks.length+" blocks…";
 const jobs=blocks.map(async b=>{
  const parts=index[b.g]?.parts||[],nodes=b.nodes.filter(n=>parts.some(p=>p.part===n.s));
  return Promise.all(nodes.map(async n=>{const key=b.g+"_"+n.s;return {n,key,data:await read(key)}}));
 });
 const data=await Promise.all(jobs);if(token!==generation)return;
 world.clear();groups.clear();
 if(fit){for(const g of painted.values())g.dispose();painted.clear()}
 byWeld=welds;
 let count=0;
 blocks.forEach((b,i)=>{
  const group=new T.Group();groups.set(b.id,group);world.add(group);
  function create(key,part,node=b.nodes[0]){
   const geometry=mode=>mode?tint(key,part,node.preview[0],node.preview[1],true):tint(key,part,palette[b.c]||"#dadde0",palette[b.d]||"#74787d",false);
   const mesh=new T.Mesh(geometry(byWeld),mat);
   mesh.userData={id:b.id,normal:mat,geometry};
   group.add(mesh);return mesh;
  }
  if(data[i].length&&data[i].every(x=>x.data)){
   count++;
   for(const {n,key,data:part} of data[i]){
    const mesh=create(key,part,n);
    mesh.applyMatrix4(transform(n));
   }
  }else{
   const mesh=create("box",fallback),lo=new V(...b.lo),hi=new V(...b.hi);
   mesh.position.addVectors(lo,hi).multiplyScalar(.5);mesh.scale.subVectors(hi,lo).addScalar(.97);
   mesh.applyMatrix4(transform(b.nodes[0]));
  }
 });
 world.updateMatrixWorld(true);
 const bounds=new T.Box3().setFromObject(world);
 bounds.getCenter(grid.position);grid.position.y=bounds.min.y-.18;grid.scale.setScalar(Math.max(1,bounds.getSize(new V()).length/48));
 if(fit||!loaded){frame(world,undefined,false);canvas.animate([{opacity:0},{opacity:1}],{duration:380})}highlight();loaded=true;
 $("info").textContent=count+" / "+blocks.length+" modeled"+(count<blocks.length?"   ·   "+(blocks.length-count)+" box previews":"");
 window.report={count,total:blocks.length,catalog:Object.keys(index).length,triangles:renderer.info.render.triangles};
}

const ghost=new T.Mesh(box,new T.MeshBasicMaterial({transparent:true,opacity:.46,depthWrite:false,side:T.DoubleSide}));
ghost.visible=false;scene.add(ghost);
export function placement(v){
 ghost.visible=!!v?.lo;
 if(ghost.visible){
  const lo=new V(...v.lo),hi=new V(...v.hi);
  ghost.position.addVectors(lo,hi).multiplyScalar(.5);ghost.position.z*=-1;
  ghost.scale.subVectors(hi,lo).addScalar(.99);
  ghost.material.color.set(v.error?'#ff5333':'#4bffcb');
 }
 draw()
}
let start;const ray=new T.Raycaster();
function pick(e){
 const r=canvas.getBoundingClientRect();
 ray.setFromCamera(new T.Vector2((e.clientX-r.left)/r.width*2-1,1-(e.clientY-r.top)/r.height*2),camera);
 const hit=ray.intersectObject(world,true)[0];
 if(hit&&window.placeTarget?.(hit.object.userData.id,[hit.point.x,hit.point.y,-hit.point.z]))return null;
 return hit?.object.userData.id;
}
canvas.addEventListener("pointerdown",e=>start=[e.clientX,e.clientY]);
canvas.addEventListener("pointerup",e=>{
 if(e.button||!start||Math.hypot(e.clientX-start[0],e.clientY-start[1])>4)return;
 const id=pick(e);if(id!==null)window.pick(id,e.ctrlKey,false);
});
canvas.addEventListener("dblclick",e=>{if(!$("placer").hidden)return;if(e.ctrlKey)window.pick(pick(e),true,true);else command("focus")});
function command(k){
 if(k==="grid"){grid.visible=!grid.visible;draw();return}
 if(k==="focus"){if(groups.has(selected.id))frame(groups.get(selected.id),camera.position.clone().sub(controls.target));return}
 frame(world,({top:new V(0,1,.0001),front:new V(0,0,-1),side:new V(1,0,0)})[k]);
}
function snapshot(w,h){
 const result=document.createElement("canvas");result.width=w;result.height=h;
 const ctx=result.getContext("2d");
 const showGhost=ghost.visible;ghost.visible=false;const prev=selected,vis=grid.visible,restore=byWeld;if(restore)displayColors(false);grid.visible=false;selected={};highlight();
 const f=Math.min(w/canvas.width,h/canvas.height)*.92;
 const dx=canvas.width*f,dy=canvas.height*f;
 ctx.drawImage(canvas,(w-dx)/2,(h-dy)/2,dx,dy);
 if(restore)displayColors(true);selected=prev;grid.visible=vis;ghost.visible=showGhost;highlight();return result.toDataURL().split(",")[1];
}
function select(s){selected=s;highlight()}
export{displayColors,load,select,command,snapshot};
