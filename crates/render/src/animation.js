(() => {
    const main = document.querySelector('main');
    const sections = main.querySelectorAll('section');
    const slider = main.querySelector('input');
    const button = main.querySelector('button');
    const output = main.querySelector('output');
    const fps = Number(main.dataset.fps);
    const loop = main.dataset.repeat === 'true';
    let index = 0, id, start;
    function frame(n) {
        sections[index].hidden = true;
        index = n;
        slider.value = n;
        output.value = (n+1)+' / '+sections.length;
        sections[n].hidden = false;
    }
    function stop() {
        cancelAnimationFrame(id);
        id = undefined;
        button.textContent = 'Play';
    }
    function tick(now) {
        const n = Math.max(0, Math.floor((now-start)*fps/1000));
        if (n >= sections.length && !loop) {
            frame(sections.length-1);
            stop();
            return;
        }
        if (n % sections.length !== index) frame(n % sections.length);
        id = requestAnimationFrame(tick);
    }
    button.onclick = () => {
        if (id !== undefined) return stop();
        if (index === sections.length-1) frame(0);
        button.textContent = 'Pause';
        start = performance.now() - index*1000/fps;
        id = requestAnimationFrame(tick);
    };
    slider.oninput = () => { stop(); frame(Number(slider.value)); };
    document.addEventListener('visibilitychange', () => { if (document.hidden) stop(); });
})();
