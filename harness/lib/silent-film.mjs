import { declaredSilent } from './board.mjs';
import { isWaived, waiverHint } from './waivers.mjs';

const CODE = 'silent-film';

/** Why a film with these sound specs may not go out, or null: it has a sound, its page waives it with a reason, or its brief declares it silent. */
export function silentProblem({ specs, authoring, brief = null }) {
  if (specs?.length || isWaived(authoring, CODE) || declaredSilent(brief)) return null;
  return 'this film has no sound. Put one effect on the action that matters most: bin/vawe sound --index "card slide" finds one of the free kit sounds (sounds/README.md) and prints its <audio> line. '
    + `A film that must be silent says so in the page: ${waiverHint(CODE)}`;
}
