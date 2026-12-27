(() => {
    'use strict';
    const root = document.querySelector('.figure');
    const svg = root.querySelector('svg');
    const out = document.querySelector('output');
    const tip = document.querySelector('[role=tooltip]');
    const view = svg.viewBox.baseVal;
    const W = view.width, H = view.height;
    const at = e => new DOMPoint(e.clientX, e.clientY).matrixTransform(svg.getScreenCTM().inverse());
    const clamp = (x, a, b) => Math.min(b, Math.max(a, x));
    let drag, separation;
    const contacts = new Map();
    const distance = () => {
        const [a,b] = contacts.values();
        return Math.hypot(a.clientX-b.clientX,a.clientY-b.clientY);
    };
    const guides = document.createElementNS(svg.namespaceURI, 'path');
    guides.setAttribute('class', 'guides');
    guides.setAttribute('style', 'fill:none;stroke:#718096;stroke-width:1;stroke-dasharray:3 3;pointer-events:none;vector-effect:non-scaling-stroke');
    svg.append(guides);
    const measure = document.getElementById('measure');
    const region = guides.cloneNode(false);
    region.setAttribute('class','selection');
    region.setAttribute('style','fill:#3885da;fill-opacity:.13;stroke:#3885da;stroke-width:1;pointer-events:none;vector-effect:non-scaling-stroke');
    svg.insertBefore(region,guides);
    let measuring = false, selection;
    function setMode(on) {
        measuring=on;
        measure.setAttribute('aria-pressed',String(on));
        selection=null;
        region.removeAttribute('d');
        clear();
    }
    measure.onclick=()=>{setMode(!measuring);root.focus({preventScroll:true});};
    function clear() {
        guides.removeAttribute('d');
        tip.hidden = true;
        out.value = selection?.text ?? '';
    }
    function move(x, y, w, h) {
        clear();
        svg.setAttribute('viewBox', [clamp(x, 0, W-w),clamp(y, 0, H-h),w,h].join(' '));
    }
    function zoom(factor, point = {x:view.x+view.width/2, y:view.y+view.height/2}) {
        const w = clamp(view.width / factor, W / 64, W);
        const ratio = w / view.width;
        move(point.x - (point.x-view.x)*ratio, point.y - (point.y-view.y)*ratio, w, w*H/W);
    }
    function reset() { setMode(false); move(0,0,W,H); }
    document.getElementById('in').onclick = () => zoom(1.5);
    document.getElementById('out').onclick = () => zoom(1/1.5);
    document.getElementById('reset').onclick = reset;
    document.getElementById('save').onclick = () => {
        const copy = svg.cloneNode(true);
        copy.querySelector('.guides').remove();
        copy.querySelector('.selection').remove();
        const file = new Blob([new XMLSerializer().serializeToString(copy)], {type:'image/svg+xml'});
        const a = document.createElement('a');
        a.href = URL.createObjectURL(file);
        a.download = 'figure.svg';
        a.click();
        setTimeout(() => URL.revokeObjectURL(a.href), 1000);
    };
    for (const legend of svg.querySelectorAll('[data-legend]')) {
        const panel = legend.closest('.rv-panel');
        legend.setAttribute('role','button');
        legend.setAttribute('tabindex','0');
        legend.setAttribute('aria-pressed','true');
        function toggle() {
            const on = legend.getAttribute('aria-pressed') !== 'true';
            for (const other of panel.querySelectorAll('[data-legend]')) {
                if (other.dataset.legend === legend.dataset.legend && other.closest('.rv-panel') === panel)
                    other.setAttribute('aria-pressed',String(on));
            }
            for (const layer of panel.querySelectorAll('[data-series]')) {
                if (layer.dataset.series === legend.dataset.legend && layer.closest('.rv-panel') === panel)
                    layer.setAttribute('visibility', on ? 'visible' : 'hidden');
            }
        }
        legend.addEventListener('click',toggle);
        legend.addEventListener('keydown',e => {
            if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); toggle(); }
        });
    }
    root.addEventListener('keydown', e => {
        const dx = view.width * 0.12, dy = view.height * 0.12;
        if (panels.length && e.shiftKey && e.key.startsWith('Arrow')) {
            if (!measuring) setMode(true);
            const panel = selection?.panel || panels[panels.length-1];
            const box = panel.viewBox.baseVal;
            if (!selection) begin(panel, {x:box.x+box.width/2,y:box.y+box.height/2});
            const q = selection.to;
            const axis = e.key==='ArrowLeft'||e.key==='ArrowRight' ? 'x' : 'y';
            const sign = e.key==='ArrowLeft'||e.key==='ArrowUp' ? -1 : 1;
            const delta = sign*(axis==='x' ? box.width : box.height)*0.02;
            measureTo({...q,[axis]:q[axis]+delta},true);
            e.preventDefault();
            return;
        }
        switch (e.key) {
            case '+': case '=': zoom(1.5); break;
            case '-': zoom(1/1.5); break;
            case 'Escape': case '0': reset(); break;
            case 'ArrowLeft': move(view.x-dx,view.y,view.width,view.height); break;
            case 'ArrowRight': move(view.x+dx,view.y,view.width,view.height); break;
            case 'ArrowUp': move(view.x,view.y-dy,view.width,view.height); break;
            case 'ArrowDown': move(view.x,view.y+dy,view.width,view.height); break;
            default: return;
        }
        e.preventDefault();
    });
    root.addEventListener('wheel', e => {
        if (e.ctrlKey || e.metaKey) return;
        e.preventDefault();
        zoom(Math.exp(clamp(-e.deltaY*0.002, -1, 1)), at(e));
    }, {passive:false});
    root.addEventListener('dblclick',e => { if (!e.target.closest('[data-legend]')) reset(); });
    root.addEventListener('pointerdown', e => {
        if (e.button !== 0 || e.target.closest('[data-legend]')) return;
        if (measuring || e.shiftKey) {
            const point=at(e);
            const panel=panels.find(el=>inside(el,point));
            if (!panel) return;
            if (!measuring) setMode(true);
            begin(panel,point);
            selection.pointer=e.pointerId;
            root.setPointerCapture(e.pointerId);
            return;
        }
        if (e.pointerType === 'touch') {
            contacts.set(e.pointerId, e);
            if (contacts.size === 2) { separation = distance(); drag = undefined; }
        }
        if (view.width >= W && e.pointerType !== 'touch') return;
        if (contacts.size < 2) drag = at(e);
        root.setPointerCapture(e.pointerId);
        root.classList.add('drag');
    });
    root.addEventListener('pointerup',e=>{
        if (selection?.pointer===e.pointerId) {
            measureTo(at(e),true);
            selection.pointer=undefined;
        }
    });
    function release(e) {
        if (selection?.pointer===e.pointerId) selection.pointer=undefined;
        contacts.delete(e.pointerId);
        drag = contacts.size === 1 ? at(contacts.values().next().value) : null;
        if (!contacts.size) root.classList.remove('drag');
    }
    root.addEventListener('lostpointercapture', release);
    root.addEventListener('pointercancel', release);
    root.addEventListener('pointerleave', clear);
    function interp(a,b,t,scale) {
        if (scale === 'linear') return a+(b-a)*t;
        if (scale === 'sqrt') return (Math.sqrt(a)*(1-t) + Math.sqrt(b)*t)**2;
        if (scale.startsWith('sym:')) {
            const k = Number(scale.slice(4));
            const f = x => Math.sign(x)*Math.log1p(Math.abs(x)/k);
            const z = f(a)*(1-t)+f(b)*t;
            return k*Math.sign(z)*Math.expm1(Math.abs(z));
        }
        return Math.exp(Math.log(a)*(1-t) + Math.log(b)*t);
    }
    const panels = Array.from(svg.querySelectorAll('svg[data-domain]')).reverse();
    measure.hidden = !panels.length;
    const inside=(panel,p)=>{
        const b=panel.viewBox.baseVal;
        return p.x>=b.x && p.x<=b.x+b.width && p.y>=b.y && p.y<=b.y+b.height;
    };
    function linked(panel,other) {
        if (panel===other) return true;
        const [a,b]=panel.dataset.domain.split(' ');
        const [u,v]=other.dataset.domain.split(' ');
        return panel.dataset.shareX && other.dataset.shareX && a===u && b===v &&
            other.dataset.scales.split(' ')[0]===panel.dataset.scales.split(' ')[0] &&
            other.closest('.rv-panel')?.parentNode.closest('.rv-panel')===panel.closest('.rv-panel')?.parentNode.closest('.rv-panel');
    }
    function begin(panel,p) {
        selection={panel,from:{x:p.x,y:p.y},to:{x:p.x,y:p.y}};
        clear();
        region.removeAttribute('d');
    }
    function measureTo(p,commit) {
        const {panel,from}=selection;
        const b=panel.viewBox.baseVal;
        selection.to={x:clamp(p.x,b.x,b.x+b.width),y:clamp(p.y,b.y,b.y+b.height)};
        const [xmin,xmax,ymin,ymax]=panel.dataset.domain.split(' ').map(Number);
        const [sx,sy]=panel.dataset.scales.split(' ');
        const tx=[from,selection.to].map(q=>(q.x-b.x)/b.width);
        const ty=[from,selection.to].map(q=>1-(q.y-b.y)/b.height);
        const x=tx.map(t=>interp(xmin,xmax,t,sx));
        const y=ty.map(t=>interp(ymin,ymax,t,sy));
        let path='';
        for (const other of panels.filter(o=>linked(panel,o))) {
            const box=other.viewBox.baseVal;
            const x1=box.x+tx[0]*box.width, w=(tx[1]-tx[0])*box.width;
            const y1=other===panel?from.y:box.y;
            const h=other===panel?selection.to.y-from.y:box.height;
            path+='M'+x1+' '+y1+'h'+w+'v'+h+'h'+(-w)+'Z';
        }
        region.setAttribute('d',path);
        const number = x => String(+x.toPrecision(6));
        selection.text='Δx '+number(x[1]-x[0])+(panel.dataset.utc?' s':'')+'    Δy '+number(y[1]-y[0]);
        const detail={panel:panels.length-1-panels.indexOf(panel),x,y};
        if(panel.dataset.right) {
            const [scale,lo,hi]=panel.dataset.right.split(' ');
            detail.right=ty.map(t=>interp(+lo,+hi,t,scale));
            selection.text+='    Δy₂ '+number(detail.right[1]-detail.right[0]);
        }
        out.value=selection.text;
        if(commit) svg.dispatchEvent(new CustomEvent('rokivisual:select',{bubbles:true,detail}));
    }
    root.addEventListener('pointermove', e => {
        if (selection?.pointer===e.pointerId) return measureTo(at(e),false);
        if (measuring && selection) return;
        if (contacts.has(e.pointerId)) contacts.set(e.pointerId, e);
        if (contacts.size === 2) {
            const [a,b] = contacts.values();
            const next = distance();
            if (next>0 && separation>0) zoom(next/separation,at({clientX:(a.clientX+b.clientX)/2,clientY:(a.clientY+b.clientY)/2}));
            separation = next;
            return;
        }
        const p = at(e);
        if (drag && view.width < W) return move(view.x+drag.x-p.x,view.y+drag.y-p.y,view.width,view.height);
        clear();
        const title = e.target.closest('path,rect,circle')?.querySelector('title');
        if (title) {
            tip.textContent = title.textContent;
            tip.hidden = false;
            tip.style.left = Math.max(0,Math.min(innerWidth-tip.offsetWidth-6,e.clientX+12))+'px';
            tip.style.top = Math.max(0,Math.min(innerHeight-tip.offsetHeight-6,e.clientY+12))+'px';
        }
        for (const panel of panels) {
            const {x,y,width:w,height:h} = panel.viewBox.baseVal;
            if (p.x < x || p.x > x+w || p.y < y || p.y > y+h) continue;
            const [a,b,c,d] = panel.dataset.domain.split(' ').map(Number);
            const [sx,sy] = panel.dataset.scales.split(' ');
            const px=interp(a,b,(p.x-x)/w,sx);
            const py=interp(c,d,1-(p.y-y)/h,sy);
            const number = x => String(+x.toPrecision(10));
            const timestamp = new Date(px*1000);
            const xText = panel.dataset.utc && Number.isFinite(timestamp.getTime())
                ? timestamp.toISOString().slice(0,19).replace('T',' ') : number(px);
            out.value = 'x  ' + xText + '    y  ' + number(py);
            if (panel.dataset.right) {
                const [scale,lo,hi] = panel.dataset.right.split(' ');
                out.value += '    y₂  ' + number(interp(+lo,+hi,1-(p.y-y)/h,scale));
            }
            let path='M'+x+' '+p.y+'h'+w;
            for (const other of panels) {
                if (!linked(panel,other)) continue;
                const box=other.viewBox.baseVal;
                const xx=box.x+(p.x-x)/w*box.width;
                path+='M'+xx+' '+box.y+'v'+box.height;
            }
            guides.setAttribute('d',path);
            break;
        }
    });
})();
