import './TimeField.css'

export const toHours=(minutes?:number|null)=>minutes==null?'':String(Number((minutes/60).toFixed(2)))
export const toMinutes=(hours:FormDataEntryValue|null)=>{
  const value=Number(hours)
  return value>0 ? Math.max(1,Math.round(value*60)) : 0
}
const pattern='(?:[01][0-9]|2[0-3]):[0-5][0-9]'
const clock=new RegExp('^'+pattern+'$')
export function slotDuration([a,b]:string[]){
  const minutes=(s:string)=>Number(s.slice(0,2))*60+Number(s.slice(3))
  return clock.test(a)&&clock.test(b)?minutes(b)-minutes(a):null
}
