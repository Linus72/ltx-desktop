import type { Delegation } from "./Delegation";
import type { ValidatorInfo } from "./ValidatorInfo";

export type StakingState = { delegated: string, undelegated: string, pendingWithdrawal: string, nPending: number, delegations: Array<Delegation>, rewardsTotal: string, validators: Array<ValidatorInfo>, };
