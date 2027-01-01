// A page whose script throws, or whose module, font or picture is missing, still draws its static HTML, so a tool must stop on it.

/** A `warning: ` line of the engine: the frame is drawn, but may not be what the author meant. */
export const isWarning = (line) => line.startsWith('warning: ');

const linesOf = async (page, pagePath, keep) => (await page.errors()).problems.filter(keep).map((line) => `${pagePath}: ${line}`);

/** One line per problem the engine reports for an open page, each naming the page. */
export const pageProblemLines = (page, pagePath) => linesOf(page, pagePath, (line) => !isWarning(line));

/** One line per warning about what the engine has drawn so far, so ask after the screenshot. */
export const pageWarningLines = (page, pagePath) => linesOf(page, pagePath, isWarning);

export async function stopOnPageProblems(page, pagePath) {
  const lines = await pageProblemLines(page, pagePath);
  if (lines.length) throw new Error(lines.join('\n'));
}
