// A post page as Reddit's thread JSON (`[postListing, commentListing]`), built
// from `shreddit-post` and the `shreddit-comment`s nested by their `depth`, so
// `model::parse_thread` reads it unchanged.
() => {
  const secs = (ts) => {
    if (!ts) return null;
    const d = new Date(ts.replace(/([+-]\d\d)(\d\d)$/, '$1:$2'));
    return isNaN(d) ? null : d.getTime() / 1000;
  };
  const num = (v) => {
    const n = v === null || v === '' ? NaN : Number(v);
    return Number.isFinite(n) ? n : null;
  };
  const listing = (children) => ({ kind: 'Listing', data: { children } });
  // the first match that belongs to this comment, not to one of its replies
  const own = (c, sel) =>
    [...c.querySelectorAll(sel)].find((el) => el.closest('shreddit-comment') === c) || null;
  const text = (el) => (el ? el.innerText.trim() : '');

  const p = document.querySelector('shreddit-post');
  if (!p) return 'null';
  const a = (name) => p.getAttribute(name);
  const prefixed = a('subreddit-prefixed-name') || '';
  const isSelf = (a('post-type') || 'text') === 'text';
  const post = {
    id: (a('id') || '').replace(/^t3_/, ''),
    title: a('post-title') || '',
    subreddit: a('subreddit-name') || prefixed.replace(/^r\//, ''),
    author: a('author') || null,
    created_utc: secs(a('created-timestamp')),
    score: num(a('score')),
    num_comments: num(a('comment-count')),
    permalink: a('permalink') || '',
    is_self: isSelf,
    url: isSelf ? null : a('content-href'),
    selftext: text(p.querySelector('[slot="text-body"]')),
  };

  const top = [];
  const stack = []; // stack[d] = children array of the last comment at depth d
  for (const c of document.querySelectorAll('shreddit-comment')) {
    const depth = Math.max(0, Number(c.getAttribute('depth')) || 0);
    const time = own(c, 'faceplate-timeago[ts]') || own(c, 'time[datetime]');
    const replies = [];
    const comment = {
      kind: 't1',
      data: {
        author: c.getAttribute('author') || null,
        score: num(c.getAttribute('score')),
        created_utc: secs(time && (time.getAttribute('ts') || time.getAttribute('datetime'))),
        body: text(own(c, '[slot="comment"]')),
        replies: listing(replies),
      },
    };
    const parent = depth === 0 ? top : stack[Math.min(depth, stack.length) - 1] || top;
    parent.push(comment);
    stack.length = depth;
    stack[depth] = replies;
  }
  return JSON.stringify([listing([{ kind: 't3', data: post }]), listing(top)]);
}
