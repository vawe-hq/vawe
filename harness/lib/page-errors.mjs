// A page whose script throws, or whose module, font or picture is missing, still draws its static HTML, so a tool must stop on it.

/** One line per problem the engine reports for an open page, each naming the page. */
export async function pageProblemLines(page, pagePath) {
  const { problems } = await page.errors();
  return problems.map((problem) => `${pagePath}: ${problem}`);
}

export async function stopOnPageProblems(page, pagePath) {
  const lines = await pageProblemLines(page, pagePath);
  if (lines.length) throw new Error(lines.join('\n'));
}
