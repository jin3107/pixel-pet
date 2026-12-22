const label = document.getElementById('text');
const wrap = document.getElementById('wrap');

window.bubbleAPI.onText((text) => {
  label.textContent = text;
  requestAnimationFrame(() => {
    const rect = wrap.getBoundingClientRect();
    window.bubbleAPI.reportSize(Math.ceil(rect.width), Math.ceil(rect.height));
  });
});
