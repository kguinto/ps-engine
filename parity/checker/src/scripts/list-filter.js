// Filters a list with its buttons and box, and keeps them in the address, so that a list can
// be linked to as it's shown. A button has `data-by` and `data-is`; a row has `data-<by>`,
// with the values it goes with. Sections with nothing left are hidden.
{
  const buttons = [...document.querySelectorAll('[data-by]')];
  const rows = [...document.querySelectorAll('[data-row]')];
  const box = document.getElementById('filter');
  const count = document.getElementById('shown');
  const chosen = new URLSearchParams(location.search);
  // Anything can be in an address, so only what a button or the box can choose is used.
  const known = new Set(['q', ...buttons.map(button => button.dataset.by)]);
  for (const by of [...chosen.keys()]) {
    if (!known.has(by)) {
      chosen.delete(by);
    }
  }

  const goesWith = row =>
    [...chosen].every(([by, value]) =>
      by === 'q'
        ? row.textContent.toLowerCase().includes(value.toLowerCase())
        : (row.dataset[by] ?? '').split(' ').includes(value),
    );

  const show = () => {
    for (const row of rows) {
      row.hidden = !goesWith(row);
    }
    for (const section of document.querySelectorAll('section')) {
      section.hidden = !section.querySelector('[data-row]:not([hidden])');
    }
    for (const button of buttons) {
      const on = (chosen.get(button.dataset.by) ?? '') === button.dataset.is;
      button.setAttribute('aria-pressed', on);
    }
    if (count) {
      count.textContent = `${rows.filter(row => !row.hidden).length} shown`;
    }
  };

  const choose = (by, value) => {
    if (value) {
      chosen.set(by, value);
    } else {
      chosen.delete(by);
    }
    try {
      history.replaceState(null, '', chosen.size ? `?${chosen}` : location.pathname);
    } catch {
      // Some browsers don't allow it for a page opened from disk. The list still filters.
    }
    show();
  };

  for (const button of buttons) {
    button.onclick = () => choose(button.dataset.by, button.dataset.is);
  }
  if (box) {
    box.value = chosen.get('q') ?? '';
    box.oninput = () => choose('q', box.value);
  }
  show();
}
