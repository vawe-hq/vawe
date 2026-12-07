/** The content of the first `<meta name="<name>">` in page html that has non-blank content, or null. Pure. */
export function metaOf(html, name) {
  const named = new RegExp(`\\bname\\s*=\\s*["']${name}["']`, 'i');
  for (const tag of html.match(/<meta\b[^>]*>/gi) || []) {
    const content = named.test(tag) ? tag.match(/\bcontent\s*=\s*["']([^"']*)["']/i)?.[1] : null;
    if (content?.trim()) return content;
  }
  return null;
}
