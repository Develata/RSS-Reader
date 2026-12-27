// Snapshot visible floating bars once per measurement. A side rail can span the
// entire viewport without covering the reading column. Use the same horizontal
// sample for the upper and lower edges, including partially clipped rows.
function readableViewport(...bars) {
    const floating = [];
    for (const bar of bars) {
        if (!bar) continue;
        const style = getComputedStyle(bar);
        if ((style.position !== 'fixed' && style.position !== 'sticky') ||
            style.visibility !== 'visible' || Number(style.opacity) === 0 ||
            bar.checkVisibility?.({opacityProperty: true}) === false) continue;
        const box = bar.getBoundingClientRect();
        if (box.width && box.height && box.bottom > 0 && box.top < innerHeight) floating.push(box);
    }
    return rect => {
        const x = (Math.max(0, rect.left) + Math.min(innerWidth, rect.right)) / 2;
        let top = 0, bottom = innerHeight;
        for (const box of floating) {
            if (box.left > x || box.right <= x) continue;
            if (box.top < innerHeight - box.bottom) top = Math.max(top, box.bottom);
            else bottom = Math.min(bottom, box.top);
        }
        return {top, bottom, visible: Math.max(rect.top, top) < Math.min(rect.bottom, bottom)};
    };
}
