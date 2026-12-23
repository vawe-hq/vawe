// A path as vawe prints it in a command, writes it in a page or keys on it: forward slashes on every OS.
// The Bash tool on Windows is a POSIX shell, so `bin/vawe dev films\x\page.html` reaches vawe as filmsxpage.html, and a page with src="assets\a.mp3" is silent on macOS.
import path from 'node:path';

/** `p` with the separator of the OS as a forward slash. A backslash in a POSIX file name stays. */
export const posixPath = (p, sep = path.sep) => p.split(sep).join('/');
