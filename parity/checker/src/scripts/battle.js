// A battle's page: remembers how its log was last shown, switches between the summary and
// the raw diff with R, hides kinds of row, unfolds lines that are the same, and shows a line
// that's linked to, which could be hidden.
{
  const ways = [...document.querySelectorAll('[name=way]')];
  const [summary, details, raw] = ways;

  const save = () => {
    try {
      localStorage.parityWay = ways.find(way => way.checked).id;
    } catch {
      // Storage can be turned off. The page works without it.
    }
  };

  const goToLink = () => {
    const target = location.hash && document.getElementById(location.hash.slice(1));
    if (!target) {
      return;
    }
    if (target.closest('.full') && summary.checked) {
      details.checked = true;
    }
    if (target.matches('.far')) {
      target.closest('.rows').classList.add('whole');
    }
    const turn = target.closest('details.turn');
    if (turn) {
      turn.open = true;
    }
    target.scrollIntoView();
  };

  try {
    const last = ways.find(way => way.id === localStorage.parityWay);
    if (last) {
      last.checked = true;
    }
  } catch {
    // As above.
  }
  for (const way of ways) {
    way.onchange = save;
  }
  for (const box of document.querySelectorAll('.kinds input')) {
    box.onchange = () => document.body.classList.toggle(`hide-${box.dataset.kind}`, !box.checked);
  }
  for (const button of document.querySelectorAll('.fold button')) {
    button.onclick = () => button.closest('.rows').classList.add('whole');
  }
  document.addEventListener('keydown', event => {
    const typing = /^(search|text)$/.test(event.target.type);
    if (
      event.key.toLowerCase() !== 'r' ||
      event.metaKey ||
      event.ctrlKey ||
      event.altKey ||
      typing
    ) {
      return;
    }
    (raw.checked ? summary : raw).checked = true;
    save();
  });
  addEventListener('hashchange', goToLink);
  goToLink();
}
