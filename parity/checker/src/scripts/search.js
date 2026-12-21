// The search box in the bar. It finds effects and battles by name, in the list that
// `search.js` in the site's top folder holds, which is loaded when it's first needed.
{
  const box = document.getElementById('find');
  const hits = document.getElementById('hits');
  let loading;

  const load = () =>
    (loading ??= new Promise(resolve => {
      const script = document.createElement('script');
      script.src = `${box.dataset.top}search.js`;
      script.onload = resolve;
      script.onerror = resolve;
      document.head.append(script);
    }));

  const link = ([name, kind, address]) => {
    const a = document.createElement('a');
    const span = document.createElement('span');
    // A battle can be on main's site instead.
    a.href = /^https:/.test(address) ? address : box.dataset.top + address;
    a.textContent = name;
    span.textContent = kind;
    a.append(span);
    return a;
  };

  box.onfocus = load;
  box.oninput = async () => {
    await load();
    const wanted = box.value.trim().toLowerCase();
    const starts = ([name]) => name.toLowerCase().startsWith(wanted);
    const found = (window.PARITY ?? [])
      .filter(([name]) => wanted && name.toLowerCase().includes(wanted))
      .sort((a, b) => starts(b) - starts(a));
    hits.replaceChildren(...found.slice(0, 10).map(link));
  };
  box.onkeydown = event => {
    if (event.key === 'Enter') {
      hits.querySelector('a')?.click();
    } else if (event.key === 'Escape') {
      box.value = '';
      hits.replaceChildren();
    }
  };
}
