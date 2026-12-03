export type Sex = 'female' | 'male' | 'intersex'
export const sexLabels: Record<Sex, string> = {
  female: 'Samica',
  male: 'Samiec',
  intersex: 'Interpłciowe',
}
export interface Description {
  bornOn: string | null
  estimatedAge: string | null
  estimatedOn: string | null
  sex: Sex | null
  breed: string | null
  coat: string | null
  marks: string | null
}
export interface DescriptionRecord extends Description {
  revision: number
}
export function emptyDescription(): Description {
  return {
    bornOn: null,
    estimatedAge: null,
    estimatedOn: null,
    sex: null,
    breed: null,
    coat: null,
    marks: null,
  }
}
