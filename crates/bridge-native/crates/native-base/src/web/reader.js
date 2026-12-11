// What the reader asks of a page it shows: where its headings are, what he selected, a scroll to a block or to words he
// marked, and the margin's marks. Evaluated in the finder's content world, which shares the page's DOM and nothing else, so
// the page's scripts see no global of this. It reads text and moves the page's scroll. What it changes: a leading h1 that
// says the title the head already says, which it hides, and the margin's marks, each a span of its own: a passage a thread
// is on (`data-armada-mark`), the words a suggested edit strikes (`data-armada-struck`) and the words it adds
// (`data-armada-added`), and the badge after a passage (`data-armada-badge`). Taking the marks out leaves the page's own text
// as it was. The Comment button over words he selected (`data-armada-comment`) is the reader's too. A block is named by its
// place among the page's block elements, `b0`, `b1`, in document order. The kit's world runs this as well, to read the
// selection it posts.
(function () {
  if (typeof globalThis.ArmadaReader === "object") return;
  const BLOCKS = "h1,h2,h3,h4,h5,h6,p,li,td,th,pre,blockquote,figcaption,armada-sketch";
  const flat = (said) => String(said == null ? "" : said).replace(/\s+/g, " ").trim();
  const blocks = () => Array.from(document.querySelectorAll(BLOCKS)).filter((el) => !el.closest("script,style,template"));
  const named = (el) => {
    const at = el ? blocks().indexOf(el) : -1;
    return at < 0 ? "" : "b" + at;
  };
  // The h2 a block stands under, where one is above it.
  const sectionOf = (el) => {
    const all = blocks();
    for (let at = el ? all.indexOf(el) : -1; at >= 0; at--) {
      if (all[at].tagName === "H2") return flat(all[at].textContent);
    }
    return "";
  };
  const MARKS = "[data-armada-mark],[data-armada-struck]";
  const unmark = () => {
    document.querySelectorAll("[data-armada-added],[data-armada-badge]").forEach((el) => el.remove());
    document.querySelectorAll(MARKS).forEach((el) => {
      const parent = el.parentNode;
      while (el.firstChild) parent.insertBefore(el.firstChild, el);
      parent.removeChild(el);
      parent.normalize();
    });
  };
  // The words under `root` as `flat` reads them, and the text node and offset of each character.
  const textIn = (root) => {
    const skip = (node) => node.parentElement && node.parentElement.closest("script,style,template,[data-armada-added],[data-armada-badge],[data-armada-comment]");
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, { acceptNode: (node) => (skip(node) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT) });
    let words = "";
    const at = [];
    let space = true;
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const text = node.nodeValue;
      for (let i = 0; i < text.length; i++) {
        const blank = /\s/.test(text[i]);
        if (blank && space) continue;
        space = blank;
        words += blank ? " " : text[i];
        at.push([node, i]);
      }
    }
    return { words, at };
  };
  // Where `quote` stands: in its block first, then anywhere in the page.
  const find = (quote, block) => {
    const want = flat(quote);
    if (!want) return null;
    const holder = /^b\d+$/.test(String(block || "")) ? blocks()[Number(String(block).slice(1))] : null;
    for (const root of [holder, document.body]) {
      if (!root) continue;
      const read = textIn(root);
      const start = read.words.indexOf(want);
      if (start >= 0) return { first: read.at[start], last: read.at[start + want.length - 1] };
    }
    return null;
  };
  // Each text node of what `find` found wrapped in a span of its own, so no element of the page is split.
  const wrap = (found, name, thread, style) => {
    const range = document.createRange();
    range.setStart(found.first[0], found.first[1]);
    range.setEnd(found.last[0], found.last[1] + 1);
    const common = range.commonAncestorContainer.nodeType === 1 ? range.commonAncestorContainer : range.commonAncestorContainer.parentNode;
    const nodes = [];
    const walker = document.createTreeWalker(common, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) if (range.intersectsNode(node)) nodes.push(node);
    const made = [];
    nodes.forEach((node) => {
      const from = node === range.startContainer ? range.startOffset : 0;
      const to = node === range.endContainer ? range.endOffset : node.nodeValue.length;
      if (to <= from) return;
      if (to < node.nodeValue.length) node.splitText(to);
      const piece = from > 0 ? node.splitText(from) : node;
      if (!/\S/.test(piece.nodeValue)) return;
      const span = document.createElement("span");
      span.setAttribute(name, thread);
      Object.entries(style).forEach(([key, value]) => span.style.setProperty(key, value));
      piece.parentNode.insertBefore(span, piece);
      span.appendChild(piece);
      made.push(span);
    });
    return made;
  };
  // The pill after a passage: the message glyph and how many messages the thread holds, or "held" where one waits to go.
  const badge = (thread, count, held, glyph) => {
    const pill = document.createElement("span");
    pill.setAttribute("data-armada-badge", thread);
    pill.setAttribute("role", "button");
    const said = held ? "Held until you send held comments" : count === 1 ? "1 message" : count + " messages";
    pill.setAttribute("title", said);
    pill.setAttribute("aria-label", said);
    [
      ["display", "inline-flex"],
      ["align-items", "center"],
      ["gap", "var(--space-1)"],
      ["height", "var(--h-badge)"],
      ["padding-inline", "var(--space-1)"],
      ["margin-inline-start", "var(--space-1)"],
      ["vertical-align", "middle"],
      ["border-radius", "calc(var(--h-badge) / 2)"],
      ["font-size", "var(--text-2xs)"],
      ["line-height", "1"],
      ["background", "color-mix(in srgb, var(--you) 16%, transparent)"],
      ["border", "var(--border-width) solid var(--you-edge)"],
      ["cursor", "pointer"],
      ["user-select", "none"],
      ["-webkit-user-select", "none"],
    ].forEach(([key, value]) => pill.style.setProperty(key, value));
    if (!held && glyph) {
      const drawn = new DOMParser().parseFromString(glyph, "image/svg+xml").documentElement;
      if (drawn && drawn.tagName.toLowerCase() === "svg") {
        drawn.setAttribute("width", "1em");
        drawn.setAttribute("height", "1em");
        drawn.setAttribute("aria-hidden", "true");
        pill.appendChild(document.importNode(drawn, true));
      }
    }
    pill.appendChild(document.createTextNode(held ? "held" : String(count)));
    return pill;
  };
  // The words he selected, the block they start in and its section; with none selected, the block at the top of the view.
  const picked = () => {
    const now = getSelection();
    let quote = "";
    let el = null;
    if (now && now.rangeCount > 0 && !now.isCollapsed) {
      quote = flat(now.toString());
      const node = now.getRangeAt(0).startContainer;
      const holder = node.nodeType === 1 ? node : node.parentElement;
      el = holder ? holder.closest(BLOCKS) : null;
    }
    if (!el) el = blocks().find((one) => one.getBoundingClientRect().bottom > 0) || null;
    return { quote, block: named(el), section: sectionOf(el) };
  };
  const COMMENT = "data-armada-comment";
  const reader = {
    // The headings in the order the page holds them, each with the block it is.
    words(title) {
      const heads = [];
      const all = blocks();
      const want = flat(title).toLowerCase();
      // The page's first block is its own title where an h1 says what the head says: drawn once, in the head.
      const first = all.find((el) => flat(el.textContent) !== "");
      if (want && first && first.tagName === "H1" && flat(first.textContent).toLowerCase() === want) first.style.setProperty("display", "none");
      all.forEach((el, at) => {
        if (/^H[1-6]$/.test(el.tagName) && el.style.display !== "none") heads.push({ level: Number(el.tagName[1]), text: flat(el.textContent), block: "b" + at });
      });
      return JSON.stringify({ heads });
    },
    // The words he selected and the block they start in; with none selected, the block at the top of the view.
    selection() {
      return JSON.stringify(picked());
    },
    // Words he selected and where they end in the view, for the Comment button over them; null with none selected.
    selected() {
      const now = getSelection();
      if (!now || now.rangeCount === 0 || now.isCollapsed) return JSON.stringify(null);
      const said = picked();
      if (!said.quote) return JSON.stringify(null);
      const range = now.getRangeAt(0);
      const rects = Array.from(range.getClientRects()).filter((one) => one.width > 0 || one.height > 0);
      const end = rects[rects.length - 1] || range.getBoundingClientRect();
      return JSON.stringify({ at: { left: end.right, top: end.top, bottom: end.bottom }, picked: said });
    },
    // The Comment button just above where his selection ends, or under it where the view has no room above; null takes it away.
    toolbar(at, glyph) {
      document.querySelectorAll("[" + COMMENT + "]").forEach((el) => el.remove());
      if (!at) return JSON.stringify(false);
      const button = document.createElement("span");
      button.setAttribute(COMMENT, "");
      button.setAttribute("role", "button");
      button.setAttribute("aria-label", "Comment");
      button.setAttribute("title", "Comment, N");
      [
        ["position", "absolute"],
        ["z-index", "2147483647"],
        ["display", "inline-flex"],
        ["align-items", "center"],
        ["gap", "var(--space-1)"],
        ["height", "var(--h-control-sm)"],
        ["padding-inline", "var(--space-2)"],
        ["border-radius", "var(--radius-md)"],
        ["background", "var(--bg-overlay)"],
        ["border", "var(--border-width) solid var(--border-default)"],
        ["color", "var(--fg-default)"],
        ["font-family", "var(--font-sans)"],
        ["font-size", "var(--text-xs)"],
        ["line-height", "1"],
        ["white-space", "nowrap"],
        ["cursor", "pointer"],
        ["user-select", "none"],
        ["-webkit-user-select", "none"],
      ].forEach(([key, value]) => button.style.setProperty(key, value));
      if (glyph) {
        const drawn = new DOMParser().parseFromString(glyph, "image/svg+xml").documentElement;
        if (drawn && drawn.tagName.toLowerCase() === "svg") {
          drawn.setAttribute("width", "1em");
          drawn.setAttribute("height", "1em");
          drawn.setAttribute("aria-hidden", "true");
          button.appendChild(document.importNode(drawn, true));
        }
      }
      button.appendChild(document.createTextNode("Comment"));
      // Under the root, not the body, so a body the page positions does not move it.
      document.documentElement.appendChild(button);
      // Placed by its own size, so it stands centred over the end of the words and inside the view.
      const gap = parseFloat(getComputedStyle(button).getPropertyValue("gap")) || 0;
      const wide = button.offsetWidth;
      const high = button.offsetHeight;
      const left = Math.min(Math.max(Number(at.left) - wide / 2, gap), Math.max(gap, document.documentElement.clientWidth - wide - gap));
      const above = Number(at.top) - high - gap;
      const top = above >= 0 ? above : Number(at.bottom) + gap;
      button.style.setProperty("left", left + window.scrollX + "px");
      button.style.setProperty("top", top + window.scrollY + "px");
      return JSON.stringify(true);
    },
    // The block scrolled to the top of the view.
    go(block) {
      const el = blocks()[Number(String(block).slice(1))];
      if (!el) return JSON.stringify(false);
      el.scrollIntoView({ block: "start", inline: "nearest" });
      return JSON.stringify(true);
    },
    // The words he marked, selected and scrolled to the middle; the block they were on where they are not found.
    show(quote, block) {
      const picked = getSelection();
      if (picked) picked.removeAllRanges();
      if (quote && typeof window.find === "function" && window.find(quote, true, false, true)) {
        const node = getSelection().getRangeAt(0).startContainer;
        const el = node.nodeType === 1 ? node : node.parentElement;
        if (el) el.scrollIntoView({ block: "center", inline: "nearest" });
        return JSON.stringify(true);
      }
      return reader.go(block);
    },
    // The marks, drawn again from `list`: each thread's passage in his colour, the one he is on stronger, a held one outlined
    // dashed in place of its tint, and a suggested edit as its struck words with the added words after them; the thread's
    // badge after the last of them. A passage the page no longer holds draws nothing.
    mark(list, glyph) {
      unmark();
      const tint = (share) => `color-mix(in srgb, var(--you) ${share}%, transparent)`;
      (Array.isArray(list) ? list : []).forEach((one) => {
        const thread = String(one.thread || "");
        if (one.struck) {
          const found = find(one.struck, one.block);
          if (!found) return;
          const struck = wrap(found, "data-armada-struck", thread, { "text-decoration": "line-through", color: "var(--diff-del-fg)", background: "var(--diff-del-bg)", "border-radius": "var(--radius-sm)" });
          const last = struck[struck.length - 1];
          if (!last) return;
          const added = document.createElement("span");
          added.setAttribute("data-armada-added", thread);
          added.textContent = String(one.added || "");
          [["color", "var(--diff-add-fg)"], ["background", "var(--diff-add-bg)"], ["border-radius", "var(--radius-sm)"], ["margin-inline-start", "var(--space-1)"]].forEach(([key, value]) => added.style.setProperty(key, value));
          last.after(added);
          added.after(badge(thread, Number(one.count) || 0, !!one.held, glyph));
          return;
        }
        const found = find(one.quote, one.block);
        if (!found) return;
        const style = one.held
          ? { outline: "var(--border-width) dashed var(--you-edge)", "outline-offset": "0", "border-radius": "var(--radius-sm)" }
          : { background: tint(one.on ? 34 : 16), "border-radius": "var(--radius-sm)" };
        const spans = wrap(found, "data-armada-mark", thread, style);
        const last = spans[spans.length - 1];
        if (last && thread !== "new") last.after(badge(thread, Number(one.count) || 0, !!one.held, glyph));
      });
      return JSON.stringify(true);
    },
    // A thread's passage brought into view a fifth of the way down, so the panel under it has room, and where it then stands
    // in the view: its words found where it draws no mark. Null where the page holds it nowhere.
    spot(thread, quote, block) {
      const marked = Array.from(document.querySelectorAll("[data-armada-mark],[data-armada-struck],[data-armada-added]")).filter((one) => ["data-armada-mark", "data-armada-struck", "data-armada-added"].some((name) => one.getAttribute(name) === thread));
      let first = marked[0] || null;
      let last = marked[marked.length - 1] || null;
      if (!first) {
        const found = find(quote, block);
        if (!found) return JSON.stringify(null);
        const range = document.createRange();
        range.setStart(found.first[0], found.first[1]);
        range.setEnd(found.last[0], found.last[1] + 1);
        first = range;
        last = range;
      }
      const top = first.getBoundingClientRect().top;
      window.scrollBy(0, top - window.innerHeight / 5);
      const head = first.getBoundingClientRect();
      const foot = last.getBoundingClientRect();
      return JSON.stringify({ left: head.left, top: head.top, bottom: Math.max(head.bottom, foot.bottom) });
    },
    // Where he is in the page: the first block in view, by its words and its place, and how far it stands from the top.
    place() {
      const all = blocks();
      const el = all.find((one) => one.getBoundingClientRect().bottom > 0);
      if (!el) return JSON.stringify({ text: "", at: -1, top: 0, y: window.scrollY });
      return JSON.stringify({ text: flat(el.textContent).slice(0, 120), at: all.indexOf(el), top: el.getBoundingClientRect().top, y: window.scrollY });
    },
    // The place `place` read, in this page: the block with the same words, else the one at the same place, back where it was.
    restore(place) {
      if (!place) return JSON.stringify(false);
      const all = blocks();
      const el = all.find((one) => place.text && flat(one.textContent).slice(0, 120) === place.text) || (place.at >= 0 ? all[place.at] : null);
      if (el) {
        el.scrollIntoView({ block: "start", inline: "nearest" });
        window.scrollBy(0, -Number(place.top || 0));
      } else {
        window.scrollTo(0, Number(place.y || 0));
      }
      return JSON.stringify(true);
    },
  };
  globalThis.ArmadaReader = reader;
})();
