const $=id=>document.getElementById(id);
const paths={
 folder:'M3 19V5h7l2 3h9v3M3 19h16l3-8H6z',library:'M4 4v16M9 4v16M14 4l5 16',edit:'M4 20l5-1L21 7l-4-4L5 15zM14 6l4 4',
 undo:'M9 5l-6 6 6 6M3 11h11q7 0 7 8',redo:'M15 5l6 6-6 6M21 11H10q-7 0-7 8',
 flask:'M9 3h6m-5 0v7L4 20q0 1 1 1h14q1 0 1-1l-6-10V3M8 14h8',
 export:'M12 3v12m-5-5 5 5 5-5M4 15v5h16v-5',layers:'M2 7l10-5 10 5-10 5zM2 12l10 5 10-5M2 17l10 5 10-5',
 group:'M3 5h18M3 12h12M3 19h8',search:'M18 10a7.5 7.5 0 1 1-15 0 7.5 7.5 0 1 1 15 0M16 16l5 5',
 pin:'M14 3l7 7-3 1-4 5-1 4-9-9 4-1 5-4zM3 21l6-6',
 link:'M10 14l4-4m-6 1-3 3a4 4 0 0 0 6 6l3-3m-4-10 3-3a4 4 0 0 1 6 6l-3 3',
 cube:'M12 2l9 5v10l-9 5-9-5V7zM3 7l9 5 9-5M12 12v10',
 map:'M3 3h18v18H3zM3 9h18M9 3v18',
 fit:'M4 10V4h6m4 0h6v6m0 4v6h-6m-4 0H4v-6',
 focus:'M20 12a8 8 0 1 1-16 0 8 8 0 0 1 16 0M12 2v5m0 10v5M2 12h5m10 0h5',
 grid:'M4 4h16v16H4zM4 9h16M4 15h16M9 4v16m6-16v16',
 expand:'M4 9V4h5m6 0h5v5M4 15v5h5m6 0h5v-5M4 4l6 6m4 4 6 6',
 sliders:'M3 7h5m4 0h9M3 17h10m4 0h4M8 5h4v4H8zM13 15h4v4h-4z',stack:'M8 8h13v13H8zM16 5V3H3v13h2',
 check:'M4 12l5 5L20 6',trash:'M3 6h18M9 6V3h6v3m-9 0 1 15h10l1-15M10 10v7m4-7v7',
 help:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M9 9a3 3 0 1 1 4 3q-1 1-1 2m0 3h.1',
 x:'M6 6l12 12M6 18 18 6',arrow:'M9 6l6 6-6 6',down:'M6 9l6 6 6-6',logic:'M5 5h14v14H5zM9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3m14-6h3m-3 6h3M10 10h4v4h-4z'
};
const icon=k=>'<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="'+paths[k]+'"/></svg>';
document.querySelectorAll('[data-i]').forEach(e=>{
 if(e.matches('button')){
  const label=e.textContent.trim();
  if(label){
   const span=document.createElement('span');span.textContent=label;
   e.replaceChildren(span);e.classList.add('labeled');
  }else{
   e.classList.add('iconOnly');
   if(e.title)e.setAttribute('aria-label',e.title.trim());
  }
 }
 e.insertAdjacentHTML('afterbegin',icon(e.dataset.i));
});
const esc=s=>String(s??'').replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;');
let model,stage,cat,blocks=[],byId=new Map(),ids=[],pin=null,dirty=false,grouped=false,folded=new Set(),plane='top',flat=false,zoom=1,pan=[0,0],hits=[],changed={},scope=[],notice,loading=false;
const pivot=()=>byId.get(ids[0]),send=(op,data={})=>window.ipc.postMessage(JSON.stringify({op,...data}));
const msg=(s,bad=false)=>{clearTimeout(notice);$('toast').textContent=s;$('toast').className='show'+(bad?' err':'');notice=setTimeout(()=>$('toast').className='',bad?6200:3600)};
const click=(k,cb)=>$(k).onclick=cb;
const set=(key,txt)=>$(key).textContent=txt;
const enable=(key,on)=>$(key).disabled=!on;
const anim=e=>{e.classList.remove('enter');void e.offsetWidth;e.classList.add('enter')};
const picked=(id,ctrl,type)=>{
 if(!byId.has(id)){if(!ctrl)select([]);return}
 const a=byId.get(id);
 if(type)select([id,...blocks.filter(b=>b.g===a.g&&b.id!==id).map(b=>b.id)]);
 else if(!ctrl)select([id]);
 else select(ids.includes(id)?ids.filter(i=>i!==id):[id,...ids]);
};
window.pick=picked;
function select(next,scroll=true){
 ids=next.filter(i=>byId.has(i));const a=pivot();const selected=new Set(ids);
 document.querySelectorAll('.row').forEach(e=>{e.classList.toggle('chosen',selected.has(+e.dataset.id));e.classList.toggle('pivot',+e.dataset.id===ids[0])});
 set('picked',ids.length+' selected');set('all',ids.length===blocks.length&&ids.length?'Deselect':'Select all');
 for(const k of ['pin','focus','same'])enable(k,!!a);enable('link',!!a&&pin!=null&&pin!==a.id);enable('remove',!!a&&ids.length<blocks.length);
 $('sequence').hidden=!ids.some(i=>byId.get(i).weapon);
 $('inspect').hidden=!a;$('nothing').hidden=!!a;
 if(scroll&&a)$('row'+a.id)?.scrollIntoView({block:'nearest'});
 stage?.select({id:a?.id,ids,pin,links:$('float').checked?a?.links:[]});
 paintMap();
 if(!a)return;
 set('name',ids.length>1?ids.length+' blocks':a.name);
 blockMeta(a);
 $('name').title=a.name;
 set('pivot',ids.length>1?'Moves and rotates around block #'+a.num+'.':'');
 set('anchor',byId.has(pin)?'Anchor   #'+byId.get(pin).num+'   '+byId.get(pin).name:'');
 for(let i=0;i<3;i++){ $('p'+i).value=a.nodes[0].p[i];$('r'+i).value=a.r[i] }
 if(!$('options').hidden)settings();
}
function rows(){
 const filter=$('filter').value.toLowerCase().trim();
 const items=blocks.filter(b=>(b.name+' '+b.num).toLowerCase().includes(filter));
 const row=b=>'<div class="row" data-id="'+b.id+'" id="row'+b.id+'"><small>'+b.num+'</small>'+icon(/logic|sensor/i.test(b.name)?'logic':'cube')+'<span>'+esc(b.name)+'</span></div>';
 if(grouped){
 const map=new Map();for(const b of items){if(!map.has(b.g))map.set(b.g,[]);map.get(b.g).push(b)}
 $('list').innerHTML=Array.from(map,([g,bs])=>'<div class="group" data-group="'+g+'">'+icon(folded.has(g)?'arrow':'down')+'<span>'+esc(bs[0].name)+'</span><small>'+bs.length+'</small></div>'+(folded.has(g)?'':bs.map(row).join(''))).join('');
 }else $('list').innerHTML=items.map(row).join('');
 if(!items.length)$('list').innerHTML='<p style="padding-left:12px">'+(blocks.length?'No matching blocks':'Open a PNG to start')+'</p>';
 select(ids,false)
}
$('filter').oninput=rows;
$('list').onmousedown=e=>{const el=e.target.closest('.row');if(el&&e.button===0){e.preventDefault();document.activeElement?.blur();picked(+el.dataset.id,e.ctrlKey,e.ctrlKey&&e.detail>=2)}};
click('list',e=>{const group=e.target.closest('.group')?.dataset.group;if(group){if(folded.has(group))folded.delete(group);else folded.add(group);rows()}});
click('group',()=>{grouped=!grouped;$('group').classList.toggle('active',grouped);if(grouped)folded=new Set(blocks.filter(b=>b.g!==pivot()?.g).map(b=>b.g));rows()});
click('same',()=>{if(pivot())picked(ids[0],true,true)});
click('all',()=>select(ids.length===blocks.length?[]:[...new Set([...ids,...blocks.map(b=>b.id)])]));
click('none',()=>select([]));
click('pin',()=>{pin=pin===ids[0]?null:ids[0];$('pin').classList.toggle('active',pin!=null);select(ids);msg(pin===null?'Anchor cleared':'Anchor pinned. Select a detached block and click Link.')});
click('link',()=>send('link',{ids,pin}));
click('float',()=>{enable('loose',!$('float').checked);if($('float').checked)$('loose').checked=false;stage?.select({id:ids[0],ids,pin,links:$('float').checked?pivot()?.links:[]});paintMap()});
for(const k of ['p','r'])$(k==='p'?'pos':'rot').innerHTML=['X','Y','Z'].map((label,i)=>'<label>'+label+'<input type="number" aria-label="'+k+label+'" id="'+k+i+'" step="'+(k==='p'?1:90)+'"></label>').join('');
const vec=k=>[0,1,2].map(j=>$(k+j).valueAsNumber);
function pending(){const a=pivot();return a&&(!$('options').hidden?Object.keys(changed).length>0:vec('p').some((v,i)=>v!==a.nodes[0].p[i])||vec('r').some((v,i)=>v!==a.r[i]))}
click('apply',()=>{
 const p=vec('p'),r=vec('r');if(!p.every(Number.isInteger)||!r.every(v=>Number.isInteger(v)&&v%90===0))return msg('Use whole cells and rotations in 90° steps.',true);
 send('transform',{ids,p,r,float:$('float').checked,loose:$('loose').checked,overlap:$('overlap').checked})
});
function tab(settingsOn){$('geometry').hidden=settingsOn;$('options').hidden=!settingsOn;$('settings').classList.toggle('active',settingsOn);$('transform').classList.toggle('active',!settingsOn);if(settingsOn&&pivot())settings();anim($(settingsOn?'options':'geometry'));document.querySelector('.scroll').scrollTop=0}
click('settings',()=>tab(true));click('transform',()=>tab(false));
function settings(type=''){
 changed={};const same=ids.map(i=>byId.get(i)),types=new Map(same.map(a=>[a.g,a.name]));
 scope=type?same.filter(b=>b.g===type):same;
 const one=type||types.size===1;
 let html=types.size===1?'':'<label class="field">Apply to<select id="scope"><option value="">All types · shared fields</option>'+[...types].map(([g,n])=>'<option value="'+g+'" '+(type===g?'selected':'')+'>'+esc(n)+'</option>').join('')+'</select></label>';
 function field(key,label,read,options=null,min=null,max=null){
 const values=[...new Set(scope.map(read))],mixed=values.length>1,value=mixed?null:values[0];
 const hint=mixed?'Mixed':'Default';const range=min!=null&&max!=null?min+' – '+max:'';
 html+='<label class="field"><b>'+esc(label)+'<small>'+range+'</small></b>';
 if(options){html+='<select data-key="'+key+'"><option value="">Keep · '+hint+'</option>'+Object.entries(options).map(([v,n])=>'<option value="'+v+'" '+(value!=null&&+v===value?'selected':'')+'>'+esc(n)+'</option>').join('')+'</select>'}
 else html+='<input data-key="'+key+'" type="number" step="any" '+(min==null?'':'min="'+min+'" ')+(max==null?'':'max="'+max+'" ')+'value="'+(value??'')+'" placeholder="'+hint+'">';
 html+='</label>';
 }
 const bool=['Off','On'];
 if(one){
 const specs=new Map(scope.flatMap(b=>b.sliders.map(s=>[s.index,s])));
 for(const [j,s]of specs)field('s'+j,s.label||'Slider '+(j+1),b=>b.sliders.find(t=>t.index===j)?.value,null,s.min,s.max);
 for(let i=0;i<Math.max(...scope.map(a=>a.toggles.length));i++)field('t'+i,'Saved toggle '+(i+1),b=>b.toggles[i],bool);
 }
 for(const [k,n] of [['c','Primary paint'],['d','Secondary paint']])field(k,n,b=>b[k],cat.palette.map((p,i)=>i+'   '+p));
 for(const [k,n]of [[7,'Delay · s'],[8,'Active time · s'],[11,'Pause · s']])field(k,n,b=>b.props[k],null,0);
 for(const [k,n]of [[15,'Positive input'],[14,'Negative input'],[9,'Toggle positive'],[10,'Toggle negative'],[16,'Custom toggle']])field(k,n,b=>b.props[k],k===14||k===15?cat.actions:bool);
 $('specs').innerHTML=html+'<p>Only changed fields apply. Some blocks ignore shared values.</p>';
 if($('scope'))$('scope').onchange=e=>settings(e.target.value);
 for(const el of $('specs').querySelectorAll('[data-key]')){
 const start=el.value;el.oninput=()=>{const key=el.dataset.key;const edit=el.value!==start&&el.value!=='';if(edit)changed[key]=+el.value;else delete changed[key];el.classList.toggle('changed',edit);enable('applySettings',Object.keys(changed).length>0)}
 }
 enable('applySettings',false)
}
click('applySettings',()=>{for(const e of $('specs').querySelectorAll('input.changed'))if(!e.reportValidity())return;send('settings',{ids:scope.map(a=>a.id),values:changed})});
function modal(title,html){set('heading',title);$('content').innerHTML=html;$('dialog').showModal()}
function close(){$('dialog').close()}
click('close',close);click('open',()=>send('open'));click('browse',()=>send('open'));click('library',()=>{if(lib)showGallery();else send('library')});
click('undo',()=>send('undo'));click('redo',()=>send('redo'));
click('remove',()=>{modal('Remove selection?','<p>Remove '+ids.length+' selected blocks and their links? You can undo this edit.</p><div class="actions"><button id="cancel">Cancel</button><button id="confirm" class="primary">Remove</button></div>');click('cancel',close);click('confirm',()=>{close();send('remove',{ids})})});
click('export',()=>{
 if(pending())return msg('Apply the inspector changes before exporting.',true);
 modal('Export blueprint','<p>Existing PNGs stay untouched. Duplicate names are numbered.</p><div class="eyebrow">Default folder</div><div style="overflow-wrap:anywhere;color:#eee">'+esc(cat.folder)+'</div><label class="field">Blueprint name<input id="exportName" maxlength="96" value="'+esc($('title').value)+'"></label><label class="switch">Use the current 3D view as thumbnail<input id="photo" type="checkbox" '+(flat||!stage?'disabled':'')+'></label><div class="actions"><button id="cancel">Cancel</button><button id="saveAs">Save As…</button><button id="save" class="primary">Save to Blueprints</button></div>');
 click('cancel',close);const exportCopy=saveAs=>{const title=$('exportName').value.trim();if(!title)return $('exportName').focus();const image=$('photo').checked?stage.snapshot(model.width,model.height):null;close();send('export',{title,image,saveAs})};click('save',()=>exportCopy(false));click('saveAs',()=>exportCopy(true))
});
let weldColors=false,savedGroups=false;
function blockMeta(a){
 const groups=[...new Set(a.nodes.map(n=>n.group))];
 set('meta','#'+a.num+'  /  '+(weldColors?'Group '+groups.join(', '):a.links.length+' links'));
}
function colorLabel(){
 const btn=$('colorMode');btn.hidden=false;
 btn.textContent=weldColors?(savedGroups?'Weld groups':'Est. weld groups'):'Saved paint';
 btn.title=weldColors?'Click to show saved paint':(savedGroups?'Show saved weld groups':'Estimate weld groups from rigid links');
 btn.setAttribute('aria-pressed',String(weldColors));
}
click('colorMode',()=>{
 weldColors=!weldColors;colorLabel();stage?.displayColors(weldColors);paintMap();
 if(pivot())blockMeta(pivot());
});
function prepareColors(v){
 savedGroups=v.savedGroups;
 if(v.fresh||(v.operation==='settings'&&v.blocks.some(b=>b.c!==byId.get(b.id)?.c||b.d!==byId.get(b.id)?.d)))weldColors=false;
 const colors=new Map();
 for(const b of v.blocks)for(const n of b.nodes){
  if(!colors.has(n.group)){
   const h=Math.round((204+colors.size*137.508)%360);
   colors.set(n.group,['hsl('+h+',78%,54%)','hsl('+((h+12)%360)+',74%,73%)']);
  }
  n.preview=colors.get(n.group);
 }
 colorLabel();
}
let dragRequest=0,dragPreview;
click('autoDrag',()=>{
 if(!blocks.length)return;
 if(pending())return msg('Apply pending changes first.',true);
 const dirs=['+Z','−Z','+X','−X','+Y','−Y','Seat forward'];
 modal('Auto no-drag',
 '<p>Scan the whole build and cover exposed faces in one direction with a connected frame and a single release.</p>'+
 '<div class="cadence"><label>Travel direction<select id="travel">'+dirs.map((d,i)=>'<option value="'+i+'" '+(i===6?'selected':'')+'>'+d+'</option>').join('')+'</select></label>'+
 '<label>Release input<select id="releaseKey">'+[66,20,65,...Array.from({length:38},(_,i)=>22+i)].map(i=>'<option value="'+i+'">'+esc(({66:'Right mouse',65:'Left mouse'})[i]||cat.actions[i])+'</option>').join('')+'</select></label>'+
 '<label>Complexity limit<select id="dragLimit"><option value="700">700 · standard</option><option value="0">Full frame · uncapped</option></select></label>'+
 '<label>Mount<select id="mount"><option value="">Automatic · base</option>'+(pin!=null&&byId.has(pin)?'<option value="'+pin+'">Pinned #'+byId.get(pin).num+'</option>':'')+'</select></label></div>'+
 '<label class="switch"><input type="checkbox" id="packDrag" checked>Use larger blocks to reduce complexity</label>'+
 '<label class="switch"><input type="checkbox" id="armDrag" checked>Cover deployed arms</label>'+
 '<div id="dragStats" role="status"></div><div id="dragNotes"></div>'+
 '<p>Export a copy. Check the direction in the aerodynamics view, then leave build mode and trigger the release. Coverage is estimated from grid cells. Moving parts and welds need an in-game test.</p>'+
 '<div class="actions"><button id="cancelDrag">Cancel</button><button id="doDrag" class="primary" disabled>Add frame</button></div>');
 let payload;
 function preview(){
  enable('doDrag',false);set('dragStats','Checking mounts and routing frame…');set('dragNotes','');
  payload={request:++dragRequest,arms:$('armDrag').checked,compact:$('packDrag').checked,direction:+$('travel').value,limit:+$('dragLimit').value,action:+$('releaseKey').value,anchor:$('mount').value===''?null:+$('mount').value};
  send('previewDrag',payload)
 }
 dragPreview=v=>{
  if(v.request!==dragRequest||!$('doDrag')||!$('dialog').open)return;
  const p=v.dragPlan;
  if(p.error){set('dragStats',p.error);return}
  const partial=p.covered<p.total,b=byId.get(p.base);
  set('dragStats',dirs[p.direction]+'   ·   '+p.covered+' / '+p.total+' exposed cells covered   ·   +'+p.added+' blocks   ·   '+p.complexity+' complexity');
  const notes=['One detachable block on #'+b.num+' '+b.name+' at ['+p.at.join(', ')+']. Checked '+p.tries+' routes.'];
  if(payload.arms)notes.push(p.motors?p.armGroups+' moving groups · '+p.armCovered+' / '+p.armTotal+' extra cells covered for both turn directions. Removing arm drag can change splitter thrust.':'No supported moving arms detected for this direction.');
  if(p.saved)notes.unshift('Full frame · '+(p.fullCost+p.saved)+' → '+p.fullCost+' blocks. Saved '+p.saved+' complexity.');
  if(p.fallback)notes.push('No driver seat found. Check the +Z direction.');
  if(p.moving)notes.push('Base group · '+p.group+' blocks. Release before moving joints.');
  if(partial)notes.push((p.total-p.covered)+' cells left uncovered.'+(p.fullCoverage>p.covered?' Uncapped covers '+p.fullCoverage+' at '+(p.complexity-p.cost+p.fullCost)+' complexity.':''));
  if(p.complexity>700)notes.push('Over 700 complexity. Check your game limit before exporting.');
  if(p.conflicts)notes.push('Release input also used by '+p.conflicts+' existing blocks.');
  if(p.existing)notes.push(p.existing+' existing detachable blocks kept. Check for an existing frame before adding another.');
  $('dragNotes').innerHTML=notes.map((n,i)=>'<p class="'+(i?'caution':'')+'">'+esc(n)+'</p>').join('');
  set('doDrag',partial?'Add partial frame':'Add frame');enable('doDrag',true)
 };
 for(const k of ['travel','releaseKey','dragLimit','mount','packDrag','armDrag'])$(k).onchange=preview;
 click('cancelDrag',close);click('doDrag',()=>{close();send('drag',payload)});
 preview()
});

let timingRequest=0,timingPreview;
click('sequence',()=>{
 if(pending())return msg('Apply your pending edits first.',true);
 const groups=new Map();
 for(const id of ids){
  const b=byId.get(id);
  if(!b.weapon)continue;
  if(!groups.has(b.g))groups.set(b.g,[]);
  groups.get(b.g).push(b);
 }
 const types=[...groups].sort((a,b)=>b[1].length-a[1].length);
 if(types.length>1){
  const all=ids.map(i=>byId.get(i)).filter(b=>b.weapon);
  groups.set('all',all);types.unshift(['all',all]);
 }
 modal('Auto weapon timing',
 '<div class="cadence"><label>Selected weapons<select id="guns">'+types.map(([g,list])=>'<option value="'+g+'">'+list.length+' × '+(g==='all'?'All weapon types':esc(list[0].name))+'</option>').join('')+'</select></label>'+
 '<label>Fire order<select id="order"><option value="id">Blueprint order</option><option value="pick">Selection order</option><option value="x">Left to right (X)</option><option value="z">Along Z</option></select></label>'+
 '<label>Timing<select id="pace"><option value="hold">Delay only · hold trigger</option><option value="auto">Fastest sustained</option><option value="double">2× one weapon</option><option value="custom">Custom gap</option></select></label>'+
 '<label id="marginBox">Extra recovery (s)<input id="margin" type="number" step="0.05" min="0" max="10" value="0"></label><label id="spacingBox">Start spacing<select id="startSpacing"><option value="cycle">Auto · by weapon</option><option value="shot">One shot apart</option><option value="manual">Manual gap</option></select></label><label id="gapBox" hidden><span id="gapTitle">Start gap (seconds)</span><input id="shotGap" type="number" step="0.01" min="0.001" max="60" value="0.1"></label></div>'+
 '<p id="recovery"></p><div id="rateSummary" role="status"></div><div id="shotTable"></div><p id="trigger"></p>'+
 '<div class="actions"><button id="cancelTiming">Cancel</button><button class="primary" id="timeApply" disabled>Apply timing</button></div>');
 let payload,lastProfile,preferredPace="auto";
 $("pace").addEventListener("input",e=>preferredPace=e.target.value);
 function preview(){
 const g=$('guns').value, list=groups.get(g).slice(),p=cat.weapons[g],order=$('order').value;
 if(order==='pick')list.reverse();
 else if(order==='id')list.sort((a,b)=>a.id-b.id);
 else {const axis=order==='x'?0:2;list.sort((a,b)=>a.nodes[0].p[axis]-b.nodes[0].p[axis]||a.id-b.id)}
 const modes=$('pace').options;
 for(const opt of [...modes].slice(1))opt.disabled=!p;
 $('pace').value=p?preferredPace:'hold';
 const pace=$('pace').value,hold=pace==='hold';
 set('gapTitle',hold?'Start gap (seconds)':'Seconds per shot');
 const known=list.every(b=>cat.weapons[b.g]);
 $('marginBox').hidden=hold;
 if(lastProfile!==g){$('margin').value=p?.margin??0;lastProfile=g}
 $('spacingBox').hidden=!hold;
 const spacing=$('startSpacing');
 for(const opt of spacing.options)opt.disabled=!known&&opt.value!=='manual';
 if(!known)spacing.value='manual';
 $('gapBox').hidden=!(hold&&spacing.value==='manual')&&pace!=='custom';
 if(p){
 set('recovery','Magazine '+p.clip+'   ·   Shot interval '+p.interval+' s   ·   Reload wait '+p.reload+' s   ·   Refill '+p.insert+' s/round');
 }
 if(hold)set('recovery',(!known?'Missing firing data for a selected type. Set a manual gap. ':spacing.value==='cycle'?'Each type’s shot interval is divided by its count. ':spacing.value==='shot'?'Each type starts one weapon per shot interval. ':'')+'Duration and pause reset to zero.');
 const different=new Set(list.map(b=>[15,14,9,10,16].map(k=>b.props[k]).join())).size>1;
 set('trigger',(different?'Inputs or toggles differ. ':'')+'Hold a shared trigger for the loop. Only timers change. '+(ids.length-list.length? (ids.length-list.length)+' other blocks skipped. ':'')+'Estimated at 60 ticks/s. If ammo drops, increase Extra recovery and reapply.');
 if(hold)set('trigger',(different?'Inputs or toggles differ. ':'')+'Hold a shared trigger. Each weapon uses its own firing and reload behavior. '+(ids.length-list.length?(ids.length-list.length)+' other blocks skipped.':''));
 enable('timeApply',false);
 payload={margin:$('margin').valueAsNumber,spacing:spacing.value,ids:list.map(b=>b.id),pace,gap:+$('shotGap').value,request:++timingRequest};
 send('previewVolley',payload)
 }
 timingPreview=v=>{
 if(v.request!==timingRequest||!$('timeApply')||!$('dialog').open)return;
 const {error,phases,period,hz,limited,active}=v.plan;
 if(error){set('shotTable','');set('rateSummary',payload.ids.length<2?'Select at least two weapons. Ctrl + double-click selects all of one type.':error);return}
 const secs=t=>(t/hz).toFixed(3);
 if(payload.pace==='hold'){
 const gaps=v.plan.gaps||phases.map(()=>payload.gap);
 const fmt=x=>Number(x.toFixed(6));
 const times=[...phases].sort((a,b)=>a-b);
 const tight=times.some((t,i)=>i&&t-times[i-1]<1/60-1e-8);
 set('rateSummary',phases.length+' weapons   ·   '+(new Set(gaps).size===1?fmt(gaps[0])+' s apart':'Spacing by type')+'   ·   Last start at '+fmt(times.at(-1))+' s'+(tight?' · Some starts may share a game tick.':''));

 $('shotTable').innerHTML='<table><thead><tr><th>Block</th><th>Weapon</th><th>Gap (s)</th><th>Delay (s)</th></tr></thead><tbody>'+phases.map((t,i)=>{const b=byId.get(payload.ids[i]);return '<tr><td>#'+b.num+'</td><td>'+esc(b.name)+'</td><td>'+fmt(gaps[i])+'</td><td>'+fmt(t)+'</td></tr>'}).join('')+'</tbody></table>';
 }else{
 set('rateSummary',(phases.length*hz/period).toFixed(2)+' shots/s   ·   '+secs(period/phases.length)+' s average gap   ·   '+secs(period)+' s loop'+(limited?' — slowed for reload or tick limits':''));
 $('shotTable').innerHTML='<table><thead><tr><th>Block</th><th>Delay (s)</th><th>Duration (s)</th><th>Pause (s)</th></tr></thead><tbody>'+phases.map((t,i)=>'<tr><td>#'+byId.get(payload.ids[i]).num+'</td><td>'+secs(t)+'</td><td>'+secs(active)+'</td><td>'+secs(period-active)+'</td></tr>').join('')+'</tbody></table>';
 }
 set('timeApply','Apply to '+phases.length+' weapons');enable('timeApply',true)
 };
 for(const k of ['guns','order','pace','startSpacing','shotGap','margin'])$(k).oninput=preview;
 click('cancelTiming',close);click('timeApply',()=>{close();send('volley',payload)});
 preview()
});

function spacingDialog(){
 if(!pivot()){close();msg('Select a pivot block first.',true);return}
 if(pending()){close();msg('Apply your pending edits first.',true);return}
 const pivotPos=pivot().nodes[0].p,selectedIds=new Set(ids);
 set('heading','Custom spacing');
 $('content').innerHTML='<div class="eyebrow">Fixed pivot</div><b>'+esc(pivot().name)+' · #'+pivot().num+'</b> &nbsp; ('+pivotPos.join(', ')+')'+
 '<label class="field">Apply to<select id="spreadScope"><option value="all">Whole blueprint · '+blocks.length+' blocks</option><option value="picked" '+(ids.length<2?'disabled':'')+'>Selected blocks · '+ids.length+'</option></select></label>'+
 '<label class="switch">Same multiplier on all axes<input type="checkbox" checked id="uniform"></label>'+
 '<div class="scales">'+['X','Y','Z'].map((axis,i)=>'<label class="field" id="scaleLabel'+i+'"><b>'+axis+' multiplier</b><input type="number" step="any" min="0" value="2" id="factor'+i+'"></label>').join('')+'</div>'+
 '<div class="actions presets">'+[0.5,1.25,1.5,2,3].map(n=>'<button data-factor="'+n+'">'+n+'×</button>').join('')+'</div>'+
 '<p id="estimate" role="status"></p><p>Distances snap to whole cells. Existing links stay in place. Tighter spacing can overlap blocks, and wider gaps can affect arms or drag release.</p>'+
 '<div class="actions"><button id="cancelScale">Cancel</button><button id="doScale" class="primary">Apply spacing</button></div>';
 const inputs=[0,1,2].map(i=>$('factor'+i));
 function preview(){
  const uniform=$('uniform').checked,selectionOnly=$('spreadScope').value==='picked';
  setLabel(uniform);
  const scale=inputs.map((e,i)=>uniform?inputs[0].valueAsNumber:e.valueAsNumber);
  let error=scale.every(n=>Number.isFinite(n)&&n>0)?'':'Enter a positive multiplier.';
  let moved=0;
  if(!error)for(const b of blocks){
   if(selectionOnly&&!selectedIds.has(b.id))continue;
   const shift=b.nodes[0].p.map((x,i)=>{const d=x-pivotPos[i];return Math.sign(d)*Math.round(Math.abs(d)*scale[i])-d});
   if(shift.some(v=>v!==0))moved++;
   if(b.nodes.some(n=>n.p.some((x,i)=>x+shift[i]<-32768||x+shift[i]>32767)))error='Outside the blueprint grid. Reduce the multiplier.';
  }
  if(!moved&&!error)error='No blocks would move after rounding.';
  set('estimate',error||moved+' blocks will move. The pivot stays fixed.');
  enable('doScale',!error);
  return {scale,selectionOnly,error};
 }
 function setLabel(uniform){
  $('scaleLabel0').firstElementChild.textContent=uniform?'Spacing multiplier':'X multiplier';
  $('scaleLabel1').hidden=$('scaleLabel2').hidden=uniform;
 }
 for(const input of inputs)input.oninput=preview;
 $('uniform').onchange=()=>{if(!$('uniform').checked)inputs[1].value=inputs[2].value=inputs[0].value;preview()};
 $('spreadScope').onchange=preview;
 for(const btn of document.querySelectorAll('[data-factor]'))btn.onclick=()=>{inputs.forEach(i=>i.value=btn.dataset.factor);preview()};
 click('cancelScale',close);
 click('doScale',()=>{const {scale,selectionOnly,error}=preview();if(error)return;close();send('spread',{ids,scale,selectionOnly})});
 for(const input of inputs)input.onkeydown=e=>{if(e.key==='Enter')$('doScale').click()};
 preview();inputs[0].focus();inputs[0].select();
}

click('experiments',()=>{
 if(!model)return msg('Open a build first.');
 modal('Experimental tools','<p>Work on a copy. Spacing can affect moving parts, drag release and handling. These tools do not guarantee damage protection.</p><button class="full" id="truss">Offset selected trusses by 8 cells</button><button class="full" id="spread">Custom spacing…</button><hr><b>Crash test seat</b><p>Export an independent seat with steering hinges for a transformation test. The helper uses a blank thumbnail and saves directly to the Blueprints folder.</p><div class="actions">'+[0,1,2].map(n=>'<button id="seat'+n+'">'+n+' hinge'+(n===1?'':'s')+'</button>').join('')+'</div>');
 click('spread',spacingDialog);for(const op of ['truss'])click(op,()=>{close();send(op,{ids,overlap:$('overlap').checked})});
 for(let n=0;n<3;n++)click('seat'+n,()=>{close();send('helper',{hinges:n,title:'Crash test - '+n+' hinges'})});
});
click('help',()=>modal('Shortcuts',[['Open blueprint','Ctrl + O'],['Export copy','Ctrl + S'],['Undo / redo','Ctrl + Z / Y'],['Select multiple','Ctrl + click'],['Select all of one type','Ctrl + double-click'],['All / none','Ctrl + A'],['Clear selection','Esc'],['Find block','/'],['Settings','F4'],['Fit / focus','Home / F'],['Grid','G'],['Hide sidebars','Tab'],['Pan / zoom','Right-drag / scroll']].map(([l,k])=>'<div class="shortcut">'+l+'<kbd>'+k+'</kbd></div>').join('')));
let lib=null,where='',timer,shown=0;
const home=()=>document.body.classList.contains('home');
const parentDir=p=>p.slice(0,Math.max(0,p.lastIndexOf('/')));
const leaf=p=>p.slice(p.lastIndexOf('/')+1);
const observe=new IntersectionObserver(entries=>{
 if(!lib||!home())return;
 const indexes=[];
 for(const entry of entries){
 const node=entry.target;
 if(!entry.isIntersecting||!node.isConnected)continue;
 observe.unobserve(node);
 const b=lib.items[+node.dataset.idx];
 if(!b.loading&&!b.src){indexes.push(b.i);b.loading=true}
 }
 while(indexes.length)send('thumb',{epoch:lib.epoch,indexes:indexes.splice(0,8)});
},{root:$('galleryScroll'),rootMargin:'300px'});
function showGallery(){
 endPlace();
 document.body.classList.add('home');$('backEdit').hidden=!model;
 if(lib){statusLib();for(const n of $('cards').querySelectorAll('button'))if(!lib.items[+n.dataset.idx].src)observe.observe(n)}
}
function closeGallery(){document.body.classList.remove('home');observe.disconnect();$('find').blur()}
function library({files,folders,epoch}){
 observe.disconnect();clearTimeout(timer);
 const items=files.map((v,i)=>{const path=v.replaceAll('\\','/');return {i,path,dir:parentDir(path),file:leaf(path)}});
 const dirs=folders.map(d=>d.replaceAll('\\','/'));
 lib={items,dirs,epoch,done:0};
 if(where!=='*'&&!dirs.includes(where))where='';
 showGallery();drawFolders();drawCards()
}
function drawFolders(){
 const {items,dirs}=lib;
 const num=d=>items.filter(b=>d==='*'||b.dir===d||d&&b.dir.startsWith(d+'/')).length;
 const button=(d,label,ico='folder',pad=0)=>'<button data-dir="'+esc(d)+'" class="dir '+(where===d?'current':'')+'" style="padding-left:'+(11+pad*15)+'px" title="'+esc(d||'Blueprints')+'">'+icon(ico)+'<span>'+esc(label)+'</span><small>'+num(d)+'</small></button>';
 $('roots').innerHTML=button('*','All blueprints','layers')+button('','Blueprints','library');
 $('tree').innerHTML=dirs.map(d=>button(d,leaf(d),'folder',d.split('/').length-1)).join('')||'<small>No subfolders</small>';
 const parts=where&&where!=='*'?where.split('/'):[];
 $('crumbs').innerHTML=(where==='*'?'<b>All blueprints</b>':'<button data-dir="">Blueprints</button>')+parts.map((p,i)=>icon('arrow')+'<button data-dir="'+esc(parts.slice(0,i+1).join('/'))+'">'+esc(p)+'</button>').join('');
 const children=dirs.filter(d=>parentDir(d)===where);
 $('folderbar').innerHTML=children.map(d=>button(d,leaf(d))).join('');
 $('folderbar').hidden=!children.length;
}
function statusLib(){
 set('libraryStatus',shown+' blueprint'+(shown===1?'':'s')+(lib.done<lib.items.length?'    ·    Reading names  '+lib.done+' / '+lib.items.length:''))
}
function fillCard(item){
 const card=$('bp'+item.i);if(!card)return;
 const name=item.name===undefined?'Reading…':item.name===null?'Preview only':item.name.trim()||'Unnamed blueprint';
 set('bn'+item.i,name);set('bc'+item.i,item.count?item.count+' blocks':'');
 card.title=name+'\n'+item.path;
 const img=$('bi'+item.i);
 if(item.src&&!img.hasAttribute('src'))img.src=item.src;
}
function drawCards(reset=true){
 if(!lib)return;
 const q=$('find').value.trim().toLowerCase(),sort=$('sort').value;
 const subset=lib.items.filter(b=>(where==='*'||b.dir===where||(q&&(!where||b.dir.startsWith(where+'/'))))&&(!q||[b.name,b.file,b.path].join(' ').toLowerCase().includes(q)));
 if(sort!=='recent')subset.sort((a,b)=>(a[sort]||a.file).localeCompare((b[sort]||b.file),undefined,{numeric:true}));
 shown=subset.length;statusLib();observe.disconnect();
 if(reset)$('galleryScroll').scrollTop=0;
 $('cards').innerHTML=subset.map(b=>'<button class="bp" id="bp'+b.i+'" data-idx="'+b.i+'"><div class="art"><img id="bi'+b.i+'" alt="" loading="lazy" decoding="async"><span id="bc'+b.i+'"></span></div><div class="caption"><b id="bn'+b.i+'"></b><small>'+esc(b.file)+'</small></div></button>').join('')||'<div class="empty">'+icon('folder')+'<b>'+(q?'No matching blueprints':'No PNGs here')+'</b><p>'+(q?'Try another name or filename.':'Open a folder or choose Open PNG.')+'</p></div>';
 for(const b of subset){fillCard(b);if(!b.src)observe.observe($('bp'+b.i))}
}
function libraryUpdate(v){
 if(!lib||v.epoch!==lib.epoch)return;
 if(v.thumbs){for(const [i,png]of v.thumbs){const b=lib.items[i];b.src=png?'data:image/png;base64,'+png:null;fillCard(b)}return}
 for(const [i,name,count]of v.details){const b=lib.items[i];b.name=name;b.count=count;lib.done++;fillCard(b)}
 statusLib();
 if($('find').value||$('sort').value==='name'){clearTimeout(timer);timer=setTimeout(()=>drawCards(false),130)}
}
click('gallery',e=>{
 const dir=e.target.closest('[data-dir]'),card=e.target.closest('[data-idx]');
 if(dir){where=dir.dataset.dir;$('find').value='';drawFolders();drawCards();anim($('cards'))}
 else if(card){const index=+card.dataset.idx;set('libraryStatus','Opening '+lib.items[index].file+'…');send('open',{index})}
});
$('find').oninput=()=>drawCards();$('sort').onchange=()=>drawCards();
click('backEdit',closeGallery);click('manual',()=>send('open'));click('reload',()=>send('library'));

$('title').oninput=()=>{dirty=true;$('dot').classList.add('on');send('pending',{value:true})};
function init(){
 for(const id of ['export','undo','redo','remove','same','pin','link','experiments','autoDrag','focus'])enable(id,false);
 rows();send('ready');
}
click('mcp',()=>send('mcpStatus'));
let placeRequest=0,placeAnchor,placePoint,placeTimer;
function chooseOptions(select,query,preferred){
 const list=cat.choices.filter(k=>k.name.toLowerCase().includes(query.trim().toLowerCase()));
 select.replaceChildren(...list.map(k=>new Option(k.name+(k.warning?' ⚠':''),k.id)));
 if(list.length)select.value=list.find(k=>k.id===preferred)?.id||list[0].id;
}
click('newBuild',()=>{
 modal('New blueprint','<label class="field">First block<input id="firstSearch" placeholder="Search block catalog"></label><select id="firstPart" size="8" style="width:100%" aria-label="First block"></select><p id="firstWarning" style="color:#ff997d" hidden></p><div class="actions"><button id="startBuild" class="primary">Start at origin</button></div>');
 const warn=()=>{const text=cat.choices.find(k=>k.id===$('firstPart').value)?.warning;set('firstWarning',text||'');$('firstWarning').hidden=!text};
 $('firstPart').onchange=warn;
 const refresh=()=>{chooseOptions($('firstPart'),$('firstSearch').value,cat.choices.find(k=>k.name==='Seat')?.id);warn();enable('startBuild',!!$('firstPart').value)};
 $('firstSearch').oninput=refresh;refresh();$('firstSearch').focus();
 click('startBuild',()=>{close();send('newBuild',{part:{block:$('firstPart').value,position:[0,0,0]}})});
});
for(const axis of 'XYZ'){
 $('placePos').insertAdjacentHTML('beforeend','<input type="number" aria-label="Position '+axis+'" min="-256" max="256" required value="0">');
 $('placeRot').insertAdjacentHTML('beforeend','<select aria-label="Rotation '+axis+'">'+[0,90,180,270].map(a=>'<option value="'+a+'">'+a+'°</option>').join('')+'</select>');
}
const coords=id=>Array.from($(id).children,e=>+e.value);
function partSpec(){
 const paint=$('placePaint').value;
 return {block:$('choosePart').value,position:coords('placePos'),rotation:coords('placeRot'),...(paint===''?{}:{primary:+paint})}
}
function endPlace(){
 clearTimeout(placeTimer);placeRequest++;$('placer').hidden=true;stage?.placement(null);
}
function displayPlacement(v){
 stage?.placement(v);
 if(v.position)v.position.forEach((n,i)=>$('placePos').children[i].value=n);
 $('placeStatus').classList.toggle('bad',!!v.error);
 set('placeStatus',v.error||'Ready · Click another face to snap, or edit XYZ.');
 enable('commitPlace',!!v.position&&!v.error);
}
function refreshPlacement(){
 const request=++placeRequest;
 clearTimeout(placeTimer);enable('commitPlace',false);
 const part=partSpec(),kind=cat.choices.find(k=>k.id===part.block);
 $('partInfo').style.color=kind?.warning?'#ff997d':'';
 set('partInfo',kind?.warning||(kind?kind.name+' · '+kind.cost+' complexity':'No matching blocks'));
 if(!kind||$('placePos').querySelector(':invalid'))return displayPlacement({error:kind?'Enter whole coordinates within ±256.':'Try a different search.'});
 set('placeStatus','Checking placement…');
 placeTimer=setTimeout(()=>send('previewPlace',{part,anchor:placeAnchor,point:placePoint,request}),45)
}
window.placeTarget=(id,point)=>{
 if($('placer').hidden||!byId.has(id))return false;
 placeAnchor=id;placePoint=point;refreshPlacement();return true
};
click('addBlock',()=>{
 if(!blocks.length)return;
 document.body.classList.remove('wide');$('placer').hidden=false;
 placeAnchor=pivot()?.id??blocks[0].id;placePoint=undefined;
 $('searchPart').value='';
 chooseOptions($('choosePart'),'', $('choosePart').value||cat.choices.find(k=>k.name==='Block 1x2')?.id);
 if(!$('placePaint').length)$('placePaint').replaceChildren(new Option('Default',''),...cat.palette.map((p,i)=>new Option(i+' · '+p,i)));
 refreshPlacement();$('searchPart').focus()
});
$('searchPart').oninput=()=>{chooseOptions($('choosePart'),$('searchPart').value,$('choosePart').value);refreshPlacement()};
$('placePos').oninput=()=>{placeAnchor=placePoint=undefined;refreshPlacement()};
$('choosePart').onchange=$('placeRot').onchange=$('placePaint').onchange=refreshPlacement;
click('cancelPlace',endPlace);
click('commitPlace',()=>{enable('commitPlace',false);send('place',{blocks:[partSpec()]})});
window.receive=async v=>{
 if(v?.placement){if(v.request===placeRequest)displayPlacement(v.placement);return}
 if(v?.mcp){
  const on=v.mcp.running;
  set('mcp',on?'MCP · On':'MCP');
  modal('Connect to Gridshift', '<p>Local clients can launch <code>gridshift.exe --mcp</code> over stdio.</p>'+
   '<h3>ChatGPT · '+(on?'Listening':'Offline')+'</h3><p>Use a Secure MCP Tunnel to connect ChatGPT to <code>http://127.0.0.1:47681/mcp</code>. Keep Gridshift open. Reading an existing build and saving a copy require approval here.</p>'+
   '<p>'+esc(v.mcp.error||'Refresh the library after saving to see new builds.')+'</p><button class="primary" id="toggleMcp">'+(on?'Stop':'Start')+' local server</button>');
  click('toggleMcp',()=>send(on?'mcpStop':'mcpStart'));return
 }
 if(v?.dragPlan)return dragPreview?.(v);
 if(v?.plan)return timingPreview?.(v);
 if(!v)return;
 if(v.error){if(!$('placer').hidden)displayPlacement(v);if(home())set('libraryStatus',v.error);else msg(v.error,true);return}
 if(v.palette){cat=v;send('start');return}
 if(v.welcome){send('library');return}
 if(v.files){library(v);return}
 if(v.details||v.thumbs){libraryUpdate(v);return}
 if(v.saved){lib=null;if(!v.helper){$('title').value=v.title;dirty=false;$('dot').classList.remove('on');set('state','Export verified')}msg('Saved  ·  '+v.saved);return}
 if(!v.blocks)return;
 if(!$('placer').hidden)endPlace();
 if(v.operation==='place'){ids=[v.blocks.at(-1).id];folded.clear();$('filter').value=''}
 if(v.fresh){
 closeGallery();if(!stage&&!flat){try{stage=await import('./scene.js')}catch(err){console.error(err);enable('three',false);viewMode(true);msg('3D unavailable · using the 2D map. '+err.message,true)}}
 model=v;ids=[v.blocks[0].id];pin=null;dirty=false;$('pin').classList.remove('active');$('filter').value='';folded.clear();grouped=false;$('group').classList.remove('active');$('title').value=(v.title||v.filename.slice(0,-4))+' - edited';$('title').title=v.filename;
 for(const id of ['float','overlap','loose'])$(id).checked=false;enable('loose',true);tab(false);pan=[0,0];zoom=1;set('state','Ready');$('list').scrollTop=0
 }else{if(['remove','undo','redo'].includes(v.operation)){pin=null;$('pin').classList.remove('active');if(v.operation==='remove')ids=[]}
 if(v.operation==='link'){$('float').checked=true;enable('loose',false)}
 msg(({place:'Block placed · B to add another · Ctrl+Z to undo',transform:'Transform applied',remove:'Selection removed',settings:'Settings applied',link:'Linked to anchor',undo:'Undone',redo:'Redone',drag:'Frame added · Release block selected · Ctrl+Z to undo',volley:'Weapon timing applied · Ctrl+Z to undo',truss:'Trusses shifted',spread:'Spacing applied · Ctrl+Z to undo'})[v.operation]||'Updated')}
 if(v.operation==='drag'){ids=[v.blocks[blocks.length].id];weldColors=false;$('filter').value='';folded.clear()}
 prepareColors(v);blocks=v.blocks;byId=new Map(blocks.map((b,i)=>{b.num=String(i+1).padStart(3,'0');return[b.id,b]}));
 set('total',blocks.length);set('stats',v.edges+' connections   ·   '+blocks.reduce((n,a)=>n+(a.nodes.length>1),0)+' multi-part blocks');
 $('dot').classList.toggle('on',v.dirty||dirty);set('state',v.dirty?'Edited':'Ready');enable('undo',v.undo);enable('redo',v.redo);enable('export',true);enable('experiments',true);enable('autoDrag',true);
 $('blank').hidden=true;rows();if(v.operation==='place')select(ids);
 if(stage)await stage.load({blocks,welds:weldColors,palette:cat.palette,fit:v.fresh||['spread','drag'].includes(v.operation)});if(flat&&['spread','drag'].includes(v.operation)){zoom=1;pan=[0,0]}
 if(flat)paintMap()
};
document.addEventListener('keydown',e=>{
 if($('dialog').open)return;
 if(home()){if(e.key==='Escape'){if($('find').value){$('find').value='';drawCards()}else if(model)closeGallery()}if(e.key==='/'&&e.target!==$('find')){e.preventDefault();$('find').focus()}if(e.ctrlKey&&e.key.toLowerCase()==='o'){e.preventDefault();send('open')}return}
 const key=e.key.toLowerCase(),ctrl=e.ctrlKey;
 if(!$('placer').hidden && (key==='escape'||(key==='enter'&&$('placer').contains(e.target)))){
  e.preventDefault();$(key==='escape'?'cancelPlace':'commitPlace').click();return
 }
 if(ctrl&&['o','s'].includes(key)){e.preventDefault();$(key==='o'?'open':'export').click();return}
 if(['INPUT','SELECT'].includes(e.target.tagName)&&e.target.type!=='checkbox'){
 if(key==='escape')e.target.blur();if(key==='enter'&&e.target.type==='number')$(e.target.dataset.key?'applySettings':'apply').click();return}
 const id=ctrl?({a:'all',z:e.shiftKey?'redo':'undo',y:'redo'})[key]:({b:'addBlock',escape:'none',home:'fit',f:'focus',f4:'settings',g:'grid',delete:'remove',tab:'expand'})[key];
 if(id){e.preventDefault();if(!e.repeat)$(id).click()}else if(key==='/'){e.preventDefault();$('filter').focus()}
});

const canvas=$('flat'),ctx=canvas.getContext('2d');
function paintMap(){
 if(!flat||!blocks.length)return;
 const w=canvas.clientWidth,h=canvas.clientHeight;if(!w||!h)return;
 canvas.width=w*devicePixelRatio;canvas.height=h*devicePixelRatio;ctx.scale(devicePixelRatio,devicePixelRatio);
 const [x,y,z]=({top:[0,2,1],front:[0,1,2],side:[2,1,0]})[plane];
 const boxes=blocks.map(b=>{
 const {m,p}=b.nodes[0];
 const point=(v,i)=>p[i]+v.reduce((n,a,k)=>n+a*m[i*3+k],0);
 const lo=[0,1,2].map(i=>Math.min(point(b.lo,i),point(b.hi,i))),hi=[0,1,2].map(i=>Math.max(point(b.lo,i),point(b.hi,i)));
 return {id:b.id,x:lo[x],y:-hi[y],z:hi[z],w:hi[x]-lo[x]+1,h:hi[y]-lo[y]+1,c:b.c}
 }).sort((a,b)=>a.z-b.z);
 let minX=Infinity,minY=Infinity,maxX=-Infinity,maxY=-Infinity;
 for(const b of boxes){minX=Math.min(minX,b.x);maxX=Math.max(maxX,b.x+b.w);minY=Math.min(minY,b.y);maxY=Math.max(maxY,b.y+b.h)}
 const s=Math.min((w-76)/(maxX-minX),(h-165)/(maxY-minY))*zoom;
 const a=w/2-(maxX+minX)*s/2+pan[0],d=h/2+12-(maxY+minY)*s/2+pan[1];
 if($('grid').classList.contains('active')){ctx.fillStyle='#48484d';for(let i=a%24;i<w;i+=24)for(let j=d%24;j<h;j+=24)ctx.fillRect(i,j,1.4,1.4)}
 hits=[];const sel=new Set(ids);
 for(const b of boxes){
 const rect=[a+b.x*s,d+b.y*s,b.w*s,b.h*s];hits.push({id:b.id,rect});
 ctx.fillStyle=weldColors?b.nodes[0].preview[0]:cat.palette[b.c]||'#88888c';ctx.fillRect(...rect);ctx.fillStyle='#ffffff26';ctx.fillRect(...rect);ctx.strokeStyle='#101012';ctx.strokeRect(...rect)
 }
 for(const hit of hits)if(sel.has(hit.id)||pin===hit.id){ctx.fillStyle=hit.id===ids[0]?'#ff965b':'#e7b594a0';if(sel.has(hit.id))ctx.fillRect(...hit.rect);ctx.strokeStyle=pin===hit.id?'#92c6ff':'#fff';ctx.strokeRect(...hit.rect)}
 set('info',plane[0].toUpperCase()+plane.slice(1)+'  /  '+blocks.length+' blocks')
}
let drag;
canvas.onpointerdown=e=>{drag=[e.offsetX,e.offsetY,...pan];canvas.setPointerCapture(e.pointerId)};
canvas.onpointermove=e=>{if(drag&&e.buttons){pan=[drag[2]+e.offsetX-drag[0],drag[3]+e.offsetY-drag[1]];paintMap()}};
canvas.onpointerup=e=>{
 const before=drag;drag=null;if(!before||e.button||Math.hypot(e.offsetX-before[0],e.offsetY-before[1])>4)return;
 const stack=hits.filter(({rect:[x,y,w,h]})=>e.offsetX>=x&&e.offsetX<=x+w&&e.offsetY>=y&&e.offsetY<=y+h).map(b=>b.id).reverse();
 if(window.placeTarget(stack[0]))return;
 picked(stack[e.ctrlKey?0:(stack.indexOf(ids[0])+1)%stack.length],e.ctrlKey,false)
};
canvas.ondblclick=e=>{if(e.ctrlKey){const hit=hits.findLast(({rect:[x,y,w,h]})=>e.offsetX>=x&&e.offsetX<=x+w&&e.offsetY>=y&&e.offsetY<=y+h);if(hit)picked(hit.id,true,true)}};
canvas.onwheel=e=>{zoom=Math.min(40,Math.max(.15,zoom*(e.deltaY<0?1.18:1/1.18)));paintMap()};
new ResizeObserver(paintMap).observe(canvas);
function viewMode(isFlat){
 flat=isFlat;canvas.hidden=!flat;$('stage').hidden=flat;$('axis').hidden=flat;$('map').classList.toggle('active',flat);$('three').classList.toggle('active',!flat);
 $('iso').hidden=flat;
 set('hint',flat?'Drag to pan  ·  Scroll to zoom  ·  Click to cycle blocks':'Drag to orbit  ·  Right-drag to pan  ·  Scroll to zoom');
 if(flat)$(plane).click();else{set('info',(window.report?.count||0)+' / '+blocks.length+' modeled');requestAnimationFrame(()=>$('iso').click())}
}
click('map',()=>viewMode(true));click('three',()=>viewMode(false));
click('expand',()=>document.body.classList.toggle('wide'));
for(const k of ['fit','focus','top','front','side','iso','grid'])click(k,()=>{
 if(k==='grid'){$('grid').classList.toggle('active');stage?.command(k);paintMap();return}
 if(k!=='focus'){document.querySelectorAll('#presets button').forEach(b=>b.classList.toggle('active',b.id===(k==='fit'?(flat?plane:'iso'):k)))}
 if(flat){
 if(k==='focus'){const target=hits.find(b=>b.id===ids[0]);if(target){const [x,y,w,h]=target.rect;const factor=Math.min(40/zoom,Math.min(canvas.clientWidth/w,canvas.clientHeight/h)*.42);pan=[(canvas.clientWidth/2-x-w/2)*factor,(canvas.clientHeight/2-y-h/2)*factor-12*(1-factor)];zoom*=factor}}
 else{if(k!=='fit')plane=k;pan=[0,0];zoom=1}paintMap()
 }else stage?.command(k)
});
window.oncontextmenu=e=>e.preventDefault();
init();
