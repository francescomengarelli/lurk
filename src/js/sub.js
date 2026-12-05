// A subreddit page's posts, as the items `model::parse_search_items` reads,
// from the attributes of each `shreddit-post`.
() => {
  const iso = (ts) => {
    if (!ts) return null;
    const d = new Date(ts.replace(/([+-]\d\d)(\d\d)$/, '$1:$2'));
    return isNaN(d) ? null : d.toISOString();
  };
  const num = (v) => {
    const n = v === null || v === '' ? NaN : Number(v);
    return Number.isFinite(n) ? n : null;
  };
  const items = [...document.querySelectorAll('shreddit-post')].map((p) => {
    const a = (name) => p.getAttribute(name);
    const prefixed = a('subreddit-prefixed-name') || '';
    return {
      id: a('id'),
      title: a('post-title'),
      subreddit: a('subreddit-name') || prefixed.replace(/^r\//, ''),
      author: a('author') || null,
      created: iso(a('created-timestamp')),
      score: num(a('score')),
      comments: num(a('comment-count')),
    };
  });
  return JSON.stringify(items.filter((i) => i.id && i.title && i.subreddit));
}
