import type { ReactElement } from 'react'
import type { Opening } from './useAgenda'

export function DailyOutline(props: {
  initial: NonNullable<Opening['sheet']>
  startMonth: boolean
  open(id: string): void
  home(): void
  goProject(id: string): void
}): ReactElement
