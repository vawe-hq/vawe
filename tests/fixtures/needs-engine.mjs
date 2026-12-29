import { engineStatus } from '../../harness/lib/engine-locate.mjs';

export const NEEDS_ENGINE = { skip: !engineStatus().found && 'no engine on this machine' };
