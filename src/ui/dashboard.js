'use strict';
const bridge=window.chrome.webview, send=a=>bridge.postMessage(String(a));
let state;
const t=(cs,en)=>state.cs?cs:en;
const searchText=()=>t('Hledat funkce a nastavení','Find tools and settings');
const empty=s=>info('help',s);
function patch(old, next) {
  if (old.nodeName !== next.nodeName) { old.replaceWith(next); return; }
  if (old.nodeType === 3) {
    if (old.data !== next.data) old.data = next.data;
    return;
  }
  if (old.matches('.vline')) return;
  for (const a of [...old.attributes]) if (!next.hasAttribute(a.name)) old.removeAttribute(a.name);
  for (const a of next.attributes) if (old.getAttribute(a.name)!==a.value) old.setAttribute(a.name,a.value);
  const children = [...next.childNodes];
  for (const [i,n] of children.entries()) {
    if (old.childNodes[i]) patch(old.childNodes[i],n);
    else old.append(n);
  }
  while (old.childNodes.length>children.length) old.lastChild.remove();
}

function mount() {
  const name=appTitle();
  $('#root').innerHTML=`<div class="app">
    <div class="navlogo"><img class="ic" src="data:image/png;base64,ICON_BYTES" alt=""><strong>${name}</strong></div>
    <div class="bar"><button class="mnav" data-a="menu" aria-label="${t('Navigace','Navigation')}">${icon('menu')}</button>
      <h2 class="toolname">${name}</h2><button class="search" data-a="search">${icon('search')}<span class="grow ellipsis">${searchText()}</span><kbd>Ctrl K</kbd></button>
      <span class="row state"></span>${I('menu',t('Všechny sekce','All sections'),'menu','ghost')}</div>
    <nav aria-label="${t('Hlavní navigace','Main navigation')}">${labels().map(([id,k,label],i)=>
      (i===3?'<div class="kicker"></div>':i===labels().length-2?'<div class="spacer"></div>':'')+
      `<button data-a="${id}" class="navitem" title="${label}" aria-label="${label}">${icon(k)}<span class="navtitle">${label}</span></button>`).join('')}</nav>
    <main></main></div>`;
}
function render(next) {
  const language=!state||next.cs!==state.cs;
  const changed=language||state.page!==next.page;
  state=next;
  document.documentElement.lang=t('cs','en');
  document.documentElement.classList.toggle('light',!state.dark);
  if(language)mount();
  $('.state').innerHTML=state.summary?dot()+esc(state.summary):'';
  for(const el of $$('.navitem')){
    const selected=el.dataset.a===String(state.nav??state.page);
    el.classList.toggle('on',selected);
    if(selected) el.setAttribute('aria-current','page'); else el.removeAttribute('aria-current');
  }
  const content=document.createElement('div');
  content.className='content';
  content.innerHTML=(state.notice?info('help',esc(state.notice)):'')+page(state);
  if(changed){
    $('main').replaceChildren(content);
    $('main').scrollTop=0;
  }else patch($('.content'),content);
}
const normalize=s=>s.toLowerCase().normalize('NFD').replace(/\p{M}/gu,'');
function find(value) {
  const q=normalize(value);
  const items=labels().concat(commands());
  const list=items.filter(([,k,l])=>normalize(l+' '+k).includes(q));
  $('dialog .tools-menu').innerHTML=list.map(([id,k,l])=>B(id,l,k)).join('')||empty(t('Nic nenalezeno','No matches'));
}
function openMenu(search){
  const dlg=$('dialog');
  dlg.innerHTML=head(search?'search':'menu',search?searchText():t('Všechny sekce','All sections'),I('close',t('Zavřít','Close'),'x','ghost'))+
    (search?`<input type="search" aria-label="${searchText()}" placeholder="${searchText()}">`:'')+'<div class="tools-menu"></div>';
  if(search) {
    find('');
    dlg.querySelector('input').oninput=e=>find(e.target.value);
  } else $('dialog .tools-menu').innerHTML=labels().map(([id,k,l])=>B(id,l,k)).join('');
  dlg.showModal();
  if(search) $('dialog input').focus();
}
document.addEventListener('keydown',e=>{
  if(e.ctrlKey&&e.key.toLowerCase()==='k'){e.preventDefault();openMenu(true)}
  else if(e.key==='Escape'&&!$('dialog').open)escapePage();
  else if(e.key==='Enter'&&e.target.matches('dialog input')){e.preventDefault();$('dialog .tools-menu button')?.click()}
});
document.addEventListener('click',e=>{
  const a=e.target.closest('button[data-a]')?.dataset.a;
  if(!a)return;
  if($('dialog').open)$('dialog').close();
  if(a==='close')return;
  if(a==='menu'||a==='search')return openMenu(a==='search');
  if(!localAction(a))send(a);
});
bridge.addEventListener('message',e=>{
  try{render(e.data)}catch(err){console.error(err);send('failed')}
});


const appTitle=()=>t('Strážce plochy','Desktop Guardian');
const labels=()=>[[10,'monitor',t('Monitory','Displays')],[40,'grid',t('Mřížka','Grid')],[113,'layer',t('Profily rozložení','Layout profiles')],[20,'pin',t('Nové ikony','New icons')],[54,'all',t('Ikony','Icons')],[69,'pic',t('Pozadí','Wallpaper')],[82,'box',t('Profily nastavení','Settings profiles')],[11,'gear',t('Nastavení','Settings')],[127,'help',t('Nápověda','Help')]];
const commands=()=>[[3,'save',t('Aktualizovat rozložení','Update layout')],[14,'refresh',t('Obnovit rozložení','Restore layout')],[41,'up',t('Importovat rozložení','Import layout')],[42,'down',t('Exportovat rozložení','Export layout')],[114,'add',t('Vytvořit profil rozložení','Create layout profile')]];
const escapePage=()=>send(22);
const orient=tall=>tall?t('Na výšku','Portrait'):t('Na šířku','Landscape');
const sides=tall=>`<div class="seg">${[false,true].map((v,i)=>`<button data-a="${118+i}" aria-pressed="${v===tall}">${icon(v?'portrait':'monitor')} ${orient(v)}</button>`).join('')}</div>`;
const actions=s=>`<div class="actions">${s}</div>`;
const opt=(k,a,i,offset=0)=>`<select data-change="${k}" aria-label="${t('Výběr','Selection')}">${a.map((v,j)=>`<option value="${j+offset}" ${i===j?'selected':''}>${esc(v)}</option>`).join('')}</select>`;
const monitors=()=>state.displays.length>1?opt('',state.displays,state.panel,600):'';
const undo=()=>I(52,t('Zpět','Undo'),'undo')+I(53,t('Znovu','Redo'),'redo');
const apply=id=>B(id,t('Použít','Apply'),'check','primary');
const save=id=>B(id,t('Uložit','Save'),'save','primary');
const cancel=()=>B(22,t('Zrušit','Cancel'),'x');
const exchange=(a,b)=>B(a,t('Importovat','Import'),'up')+B(b,t('Exportovat','Export'),'down');
const glyph=(img,name)=>img?`<img draggable="false" alt="" src="data:image/png;base64,${img}">`:`<span class="letter">${esc(name[0]||'·')}</span>`;
let seq=0;
function wall(d,edit=false,ratio=16/9){
 if(!d)return '';
 const id='wave'+seq++, [b,c,f]=['#061a4b','#208aff','#56edff'];
 const lines=Array.from({length:39},(_,i)=>`<path d="M-50 ${305+i*5} C260 ${360+i*6},490 ${i*13-125},1060 ${i*10+104}" opacity="${.14+Math.sin(i/38*Math.PI)*.34}"/>`).join('');
 const {columns:x,rows:y}=d.spec;
 const [[a,r],[u,v]]=d.zone||[[0,0],[0,0]];
 const zone=d.zone?`<div class="drop" style="--left:${Math.min(a,u)*100/x}%;--top:${Math.min(r,v)*100/y}%;width:${(Math.abs(a-u)+1)*100/x}%;height:${(Math.abs(r-v)+1)*100/y}%">${icon('add')}${t('Nové ikony','New icons')}</div>`:'';
 const cells=d.items.map(([[i,j],name,img])=>`<span class="mark" style="grid-area:${j+1}/${i+1}" title="${esc(name)}">${glyph(img,name)}</span>`).join('');
 const sel=edit&&state.selected?`<div class="selected" style="grid-area:${state.selected[1]+1}/${state.selected[0]+1}"></div>`:'';
 return `<div class="wall ${d.tall?'portrait':''} ${edit?'gridon':''}" style="--ratio:${d.tall?1/ratio:ratio};--cols:${x};--rows:${y}">
 <svg class="art" viewBox="0 0 1000 560" preserveAspectRatio="none"><defs><linearGradient id="${id}" x2=".8" y2="1"><stop stop-color="${c}"/><stop offset=".47" stop-color="${b}"/><stop offset="1" stop-color="${c}"/></linearGradient><radialGradient id="l${id}"><stop stop-color="${f}" stop-opacity=".6"/><stop offset="1" stop-color="${f}" stop-opacity="0"/></radialGradient><g id="g${id}" fill="none" stroke="${f}" stroke-width="1.5">${lines}</g></defs><rect width="1000" height="560" fill="url(#${id})"/><ellipse cx="70" cy="440" rx="480" ry="260" fill="url(#l${id})"/><ellipse cx="840" cy="150" rx="330" ry="210" fill="url(#l${id})" opacity=".65"/><use href="#g${id}"/><use href="#g${id}" transform="translate(0 580) scale(1 -1)" opacity=".68"/></svg>
 <div class="desktopicons" ${edit?'data-board tabindex="0" role="grid" aria-label="'+t('Mřížka','Grid')+'"':''}>${zone}${cells}${sel}</div><div class="task">${d.items.slice(0,6).map(([,name,img])=>glyph(img,name)).join('')}</div></div>`;
}
function home(d){
 return title(t('Moje monitory','My displays'),d.profiles?.[d.index]?esc(d.profiles[d.index]):'',B(14,t('Obnovit','Restore'),'refresh')+B(3,t('Aktualizovat rozložení','Update layout'),'save','primary'))+
 `<div class="stack"><div class="panels">${(d.panels||[]).map((monitor,i)=>`<div class="tile display">${head(monitor.primary?'laptop':'monitor',esc(d.displays[i]),tag(monitor.primary?t('Hlavní displej','Primary display'):t('Rozšířený','Extended'),'good'))}
 <div class="duo">${monitor.sides.map((side,j)=>side?`<button class="side" data-a="edit:${i*2+j}"><span class="preview">${wall(side,false,d.ratios[i])}</span><span class="between winfo"><b>${orient(j)} · ${side.spec.columns} × ${side.spec.rows}</b>${monitor.tall===side.tall?tag(t('Aktivní','Active'),'good'):''}</span>
 <span class="between"><span class="dim">${t('Počet ikon','Icons')} · ${side.items.length}</span><span class="edit">${icon('sliders')}${t('Upravit','Edit')}</span></span></button>`:'').join('')}</div></div>`).join('')||empty(t('Uložte první rozložení.','Capture your first layout.'))}</div>
 <div class="card">${head('layer',t('Uložená rozložení','Saved layouts'),actions(undo()))}
 ${spec(t('Aktivní rozložení','Current layout'),'',actions(opt('',d.profiles||[],d.index,1000)+B(13,t('Nové','New'),'add')))}
 ${spec(t('Přenos rozložení','Transfer layout'),'',actions(exchange(41,42)))}
 ${d.history?.length?`<details><summary>${t('Historie','History')}</summary>${d.history.map(([i,stamp])=>spec(esc(stamp),'',B(100000+i,t('Obnovit','Restore'),'clock'))).join('')}</details>`:''}</div></div>`;
}
const step=(name,n,a,b)=>`<div class="field">${name}<div class="step">${I(a,name+' −','minus','ghost')}<b>${n}</b>${I(b,name+' +','add','ghost')}</div></div>`;
function editor(d){
 const g=d.grid,plan=d.page===113,area=d.page===20;
 const top=title(area?t('Nové ikony','New icons'):plan?t('Profily rozložení','Layout profiles'):t('Mřížka ikon','Icon grid'),area?t('Vyberte dva protilehlé rohy oblasti na hlavním monitoru.','Select two opposite corners on the main display.'):t('Přetáhněte ikonu do jiné buňky. Obsazené buňky si místa vymění.','Drag an icon to a cell. Occupied cells swap places.'),plan?B(114,t('Nový profil','New profile'),'add')+(g?apply(121):''):area?save(68):undo()+save(43));
 if(!g)return top+info('monitor',t('Vytvořte si profil i pro odpojený monitor.','Create a profile even for a disconnected monitor.'));
 const s=g.spec,ratio=plan?d.ratios[d.ratio]:[d.ratios[area?0:d.panel]||16/9,1];
 return top+`<div class="card stack"><div class="between">${sides(g.tall)}${plan?actions(opt('plan:',d.plans,d.index)+opt('',d.ratios.map(([a,b])=>g.tall?b+' ∶ '+a:a+' ∶ '+b),d.ratio,400)+I(117,t('Smazat profil','Delete profile'),'trash')):area?'':actions(monitors()+I(131,t('Zvětšit mřížku','Expand grid'),'expand'))}</div>
 <div class="boardLayout ${d.expanded||area?'full':''}"><div>${wall(g,true,ratio[0]/ratio[1])}</div>
 ${area?actions(B(65,t('Vpravo nahoře','Top right'),'pin')+B(66,t('Uprostřed','Center'),'add')+B(67,t('Nejbližší volné místo','Nearest free cell'),'grid')):`<div class="stack">
 ${head('grid',d.selected?t('Buňka ','Cell ')+(d.selected[0]+1)+' × '+(d.selected[1]+1):'')}
 ${step(t('Sloupce','Columns'),s.columns,44,45)+step(t('Řádky','Rows'),s.rows,46,47)+step(t('Velikost ikon','Icon size'),s.size+' px',48,49)}
 ${B(50,t('Vložit sloupec vlevo','Insert column before'),'add')+B(51,t('Vložit řádek nad','Insert row above'),'add')}
 ${plan?info('save',t('Změny se ukládají do profilu. Tlačítkem Použít ho přenesete na monitor.','Edits are saved to this profile. Apply transfers it to the display.'))+monitors():d.fits?'':info('help',t('Zkontrolujte velikost mřížky a ikon.','Check grid and icon sizes.'))}</div>`}</div></div>`;
}
function iconsPage(d){
 const kinds=[t('Všechny','All'),t('Nové','New'),t('Přesunuté','Moved'),t('Skryté','Hidden')];
 return title(t('Ikony','Icons'),'',d.filter===2&&!d.query?B(110,t('Vrátit všechny','Restore all'),'undo'):'')+
 `<div class="stack">${actions([55,77,104,56].map((id,i)=>B(id,kinds[i],'',d.filter===i?'soft':'')).join('')+`<input type="search" id="query" placeholder="${t('Najít ikonu','Find icon')}" value="${esc(d.query)}">`)}
 <div class="card">${d.items?.map((x,i)=>`<div class="spec"><div class="pair"><span class="itemLogo">${glyph(x.img,x.name)}</span>${sub(esc(x.name),x.hidden?kinds[3]:x.moved?kinds[2]:x.pending?kinds[1]:'')}</div>
 ${actions((x.moved?B(105+i,t('Vrátit','Restore'),'undo'):'')+(x.moved||x.pending?B(72+i,t('Zařadit','Accept'),'check'):'')+B(60+i,x.hidden?t('Zobrazit','Show'):t('Skrýt','Hide'),'eye'))}</div>`).join('')||empty(t('Žádné ikony','No icons'))}</div>
 ${actions((d.index?I(57,t('Zpět','Back'),'back'):'')+tag((d.index+1)+' / '+Math.max(1,Math.ceil(d.total/5)))+((d.index+1)*5<d.total?I(58,t('Další','Next'),'arrow'):''))}</div>`;
}

function page(d){
 seq=0;
 switch(d.page){
 case 10:return home(d);
 case 40:case 113:case 20:return editor(d);
 case 54:return iconsPage(d);
 case 69:case 90:{
   const edit=d.page===90;
   return title(edit?t('Barvy a obrázek','Colours and image'):t('Pozadí','Wallpaper'),'',edit?cancel()+save(103):B(90,t('Upravit barvy','Edit colours'),'sliders','primary'))+
   `<div class="card stack"><div class="between">${sides(d.tall)}${monitors()}</div>
    <div class="boardLayout">${d.wall?`<img class="waves" alt="${t('Náhled','Preview')}" src="data:image/png;base64,${d.wall}">`:empty(t('Náhled není dostupný','Preview unavailable'))}
    <div class="stack">${edit?d.palette.colors.map((c,i)=>`<div class="field">${B(91+i,[t('Uložené','Saved'),t('Přesunuté','Moved'),t('Nové','New')][i],'edit')}<div class="swatch" style="background:#${c.rgb.toString(16).padStart(6,'0')}"></div>${step(t('Sytost','Saturation'),c.saturation+' %',94+i*2,95+i*2)}</div>`).join('')+
    B(100,t('Vybrat obrázek','Choose image'),'pic')+B(101,t('Použít vlny','Use waves'),'pulse')+B(102,t('Výchozí barvy','Reset colours'),'refresh'):
    spec(t('Dynamické pozadí','Dynamic wallpaper'),'',sw(70,d.waves,t('Pozadí','Wallpaper')))+
    actions([0,1,5,12].map((n,i)=>B(78+i,n?'+'+n:t('Aktuální','Live'),'',n===d.sample?'soft':'')).join(''))+
    B(71,t('Označit všechny jako zařazené','Accept all icons'),'check')+B(54,t('Spravovat ikony','Manage icons'),'all')}</div></div></div>`;
 }
 case 82:return title(t('Profily nastavení','Settings profiles'),'',B(84,t('Uložit nový','Save new'),'add','primary'))+
  `<div class="stack"><div class="card">${head('box',t('Nastavení aplikace','Application settings'),actions(exchange(86,87)))}
  ${spec(t('Profil','Profile'),'',opt('preset:',[t('Aktuální nastavení','Current settings'),...d.presets],(d.index??-1)+1))}
  ${d.index!=null?actions(apply(85)+B(88,t('Přepsat aktuálním nastavením','Overwrite with current settings'),'save')+B(89,t('Smazat','Delete'),'trash')):''}</div></div>`;
 case 11:return title(t('Nastavení','Settings'))+`<div class="card">${head('gear',t('Vzhled a chování','Appearance and behaviour'))}
   ${spec(t('Motiv','Theme'),'',opt('',d.themes,d.theme,500))}
   ${spec(t('Jazyk','Language'),'',opt('',['Čeština','English'],d.cs?0:1,16))}
   ${spec(t('Automatická obnova','Automatic restore'),'',sw(19,d.protect,t('Automatická obnova','Automatic restore')))}
   ${spec(t('Spouštět s Windows','Start with Windows'),'',sw(21,d.startup,t('Po přihlášení','At sign-in')))}${pick(82,'box',t('Profily nastavení','Settings profiles'),'')}</div>`;
 default:return title(d.page===114?t('Nový profil rozložení','New layout profile'):d.page===84?t('Nový profil nastavení','New settings profile'):t('Nové rozložení','New layout'))+
   `<div class="card stack"><label class="field">${t('Název','Name')}<input id="name" maxlength="48"></label>${actions(cancel()+save('create'))}</div>`;
 }
}
function localAction(a){
 if(a!=='create')return false;
 const n=$('#name').value.trim();if(n)send('create:'+n);else $('#name').focus();return true;
}
document.addEventListener('change',e=>{if(e.target.matches('[data-change]'))send(e.target.dataset.change+e.target.value)});
document.addEventListener('input',e=>{if(e.target.id==='query')send('query:'+e.target.value)});
document.addEventListener('keydown',e=>{
 if(e.target.id==='name'&&e.key==='Enter')return localAction('create');
 if(e.target.matches('input,select')||$('dialog').open)return;
 if(e.ctrlKey&&['z','y','f'].includes(e.key.toLowerCase())){e.preventDefault();send({z:52,y:53,f:54}[e.key.toLowerCase()])}
});
function at(el,e){
 const r=el.getBoundingClientRect(),s=state.grid.spec;
 const x=Math.floor((e.clientX-r.left)*s.columns/r.width),y=Math.floor((e.clientY-r.top)*s.rows/r.height);
 return x>=0&&y>=0&&x<s.columns&&y<s.rows?[x,y]:null;
}
let drag;
document.addEventListener('pointerdown',e=>{
 const el=e.target.closest('[data-board]');if(!el||e.button!==0)return;
 const from=at(el,e);if(!from)return;
 el.setPointerCapture(e.pointerId);
 drag={el,from,node:e.target.closest('.mark'),x:e.clientX,y:e.clientY,id:e.pointerId};
});
document.addEventListener('pointermove',e=>{
 if(!drag||drag.id!==e.pointerId||!drag.node||state.page===20)return;
 drag.node.style.transform=`translate(${e.clientX-drag.x}px,${e.clientY-drag.y}px) scale(1.13)`;drag.node.style.zIndex=3;
});
function drop(e){
 if(!drag||drag.id!==e.pointerId)return;
 const {el,from,node}=drag;drag=null;
 if(node){node.style.transform='';node.style.zIndex=''}
 const dest=at(el,e);if(!dest||e.type!=='pointerup')return;
 if(state.page===20&&String(from)!==String(dest)){send('region:'+from+':'+dest)}
 else send('cell:'+(node?from+':':'')+dest);
}
for(const type of ['pointerup','pointercancel','lostpointercapture'])document.addEventListener(type,drop);
send('ready');
