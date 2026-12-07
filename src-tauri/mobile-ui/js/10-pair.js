/* 屏 1：配对（6 位数字码，5 分钟内有效，错 3 次作废） */

function refreshCodeState() {
  const v = ($('code').value || '').replace(/\D/g, '');
  $('code').value = v;
  $('pairBtn').disabled = v.length !== 6;
}
$('code').addEventListener('input', refreshCodeState);

$('pairBtn').addEventListener('click', async () => {
  const code = $('code').value;
  $('pairBtn').disabled = true;
  $('pairMsg').textContent = '';
  try {
    const r = await fetch('/m/api/pair', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ code }),
    });
    const j = await r.json();
    if (!j.ok) {
      $('pairMsg').textContent = j.error || '配对失败';
      return;
    }
    state.token = j.token;
    localStorage.setItem(TOKEN_KEY, state.token);
    await goStories();
    maybeNotice();
  } catch (e) {
    $('pairMsg').textContent = '连不上电脑：' + e.message;
  } finally {
    $('pairBtn').disabled = false;
  }
});

/** 首次配对成功后弹一次：电脑软件不能关（用户定的文案）。 */
function maybeNotice() {
  if (localStorage.getItem('sw_mobile_notice')) return;
  localStorage.setItem('sw_mobile_notice', '1');
  setTimeout(() => {
    alert('电脑上的软件请不要关闭 —— 关闭了就不能正常运行，顶多点击「最小化」。');
  }, 300);
}
