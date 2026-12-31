/** Finished work that a person has not approved yet. */
import type { Record as WorkRecord } from '../../api/Record';
import { ofKind } from '../shell/desk';

export const waitingReviews = (work: readonly WorkRecord[]) => ofKind(work, 'review').filter((r) => r.work.state !== 'live');
