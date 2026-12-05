// The search page's results, as the items `model::parse_search_items` reads.
// For each post-title link, the item is the highest ancestor holding only that
// link; its tracking context, first timestamp and first two numbers make the post.
() => {
  const sel = 'a[data-testid="post-title"]';
  const tracking = (el) => {
    try { return JSON.parse(el.getAttribute('data-faceplate-tracking-context')) || {}; }
    catch (e) { return {}; }
  };
  const iso = (ts) => {
    if (!ts) return null;
    const d = new Date(ts.replace(/([+-]\d\d)(\d\d)$/, '$1:$2'));
    return isNaN(d) ? null : d.toISOString();
  };
  const num = (el) => {
    const n = el ? Number(el.getAttribute('number')) : NaN;
    return Number.isFinite(n) ? n : null;
  };
  const items = [...document.querySelectorAll(sel)].map((link) => {
    let item = link;
    while (item.parentElement && item.parentElement.querySelectorAll(sel).length === 1) {
      item = item.parentElement;
    }
    const ctx = tracking(link.closest('[data-faceplate-tracking-context]'));
    const post = ctx.post || {};
    const numbers = item.querySelectorAll('faceplate-number[number]');
    const time = item.querySelector('faceplate-timeago[ts]');
    return {
      id: post.id,
      title: post.title || link.textContent.trim(),
      subreddit: (ctx.subreddit || {}).name,
      author: (ctx.profile || {}).name || null,
      created: iso(time && time.getAttribute('ts')),
      score: num(numbers[0]),
      comments: num(numbers[1]),
    };
  });
  return JSON.stringify(items.filter((i) => i.id && i.subreddit));
}
