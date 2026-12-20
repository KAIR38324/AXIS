import {useEffect,useLayoutEffect, useRef} from 'react'
import './interaction.css'

export const ease='cubic-bezier(.2,.78,.22,1)'
export const reduced=()=>matchMedia('(prefers-reduced-motion: reduce)').matches

let departing:HTMLElement|undefined
function clearExit(){
  departing?.remove()
  departing=undefined
}

// React removes conditional layers immediately. Keep a short, inert visual
// copy only. It must never compete for focus, form submission or accessibility.
function leave(el:HTMLElement){
  if(!el.isConnected || reduced() || !el.offsetWidth || el.querySelector('input[type=password], [data-secret]'))return
  clearExit()
  const box=el.getBoundingClientRect()
  const drawer=el.classList.contains('details')
  const copy=document.createElement('div')
  copy.className=el.className
  copy.inert=true
  copy.setAttribute('aria-hidden','true')
  copy.dataset.exiting=''
  const style=getComputedStyle(el)
  Object.assign(copy.style,{position:'fixed',left:box.left+'px',top:box.top+'px',margin:0,
    width:box.width+'px',height:box.height+'px',display:style.display,flexDirection:style.flexDirection,
    background:style.background,opacity:style.opacity,zIndex:90,animation:'none',overflow:'hidden'})
  for(const node of Array.from(el.childNodes))copy.append(node.cloneNode(true))
  for(const child of Array.from(copy.querySelectorAll('[id],[data-testid],[name],[autofocus],[form]'))){
    for(const key of ['id','data-testid','name','autofocus','form'])child.removeAttribute(key)
  }
  const host=el.parentElement?.closest('dialog[open]')??document.body
  host.append(copy)
  departing=copy
  copy.scrollTop=el.scrollTop
  const scroll=copy.querySelector('.detail-scroll')
  if(scroll)scroll.scrollTop=el.querySelector('.detail-scroll')?.scrollTop??0
  const a=copy.animate([{}, {opacity:0,translate:drawer?'24px 0':'0 5px'}],{duration:145,easing:ease})
  a.oncancel=a.onfinish=()=>{copy.remove();if(departing===copy)departing=undefined}
}
export function menuMotion(el:HTMLElement|null){
  if(!el)return
  clearExit()
  return ()=>leave(el)
}
export function useModal(){
  const ref=useRef<HTMLDialogElement>(null)
  useLayoutEffect(()=>{
    const el=ref.current!
    const from=document.activeElement
    clearExit()
    el.showModal()
    el.querySelector<HTMLElement>('.find-input, input[autofocus]')?.focus()
    return ()=>{
      leave(el)
      el.close()
      if(from instanceof HTMLElement && from.isConnected)from.focus({preventScroll:true})
    }
  },[])
  return ref
}

function keyboard(event:KeyboardEvent){
  if(event.defaultPrevented || event.isComposing)return
  const target=event.target as HTMLElement
  const dialog=target.closest?.('dialog[open]')
  if(dialog && event.key==='Tab'){
    const controls=Array.from(dialog.querySelectorAll<HTMLElement>(
      'button,input,select,textarea,a[href],[tabindex],[contenteditable=true]'
    )).filter(el=>el.tabIndex>=0 && el.getClientRects().length && !el.matches(':disabled') && !el.closest('[inert]'))
    const first=controls[0],last=controls.at(-1)
    if(!first || !last)return
    if(event.shiftKey ? target===first : target===last){
      event.preventDefault()
      ;(event.shiftKey?last:first).focus()
    }
    return
  }
  if(dialog || !['ArrowDown','ArrowUp'].includes(event.key) || target.matches('input,textarea,select'))return
  const menu=target.closest('.axis-menu') ?? (target.matches('[aria-expanded=true]')?document.querySelector('.axis-menu:not([inert])'):null)
  if(!menu)return
  const items=Array.from(menu.querySelectorAll<HTMLElement>('button:enabled,input[type=checkbox]:enabled'))
  const i=items.indexOf(target)
  const step=event.key==='ArrowDown'?1:-1
  const next=items[i<0?(step===1?0:items.length-1):(i+step+items.length)%items.length]
  if(next){event.preventDefault();next.focus()}
}

// One timer for the entire shell. Never add per-row listeners to the virtual grid.
export function useInteraction(){
  useEffect(()=>{
    const controller=new AbortController()
    const options={signal:controller.signal,capture:true}
    let timer=0
    let target:HTMLElement|undefined
    let original:string|null=null
    let hint:HTMLElement|undefined
    function clear(){
      clearTimeout(timer)
      hint?.remove()
      if(target && original && !target.hasAttribute('title'))target.title=original
      hint=target=undefined
      original=null
    }
    function hover(e:PointerEvent){
      if(e.buttons || e.pointerType==='touch' || !(e.target instanceof Element))return
      const el=e.target.closest<HTMLElement>('button[title],button[data-plan],button[data-hint]')
      if(!el || target===el || el.closest('[inert],dialog') || el.matches(':disabled'))return
      clear()
      target=el
      original=el.getAttribute('title')
      const text=original || el.dataset.hint || el.getAttribute('aria-label')
      if(!text)return
      el.removeAttribute('title')
      const plan=el.hasAttribute('data-plan')
      timer=window.setTimeout(()=>{
        if(!el.isConnected || !el.matches(':hover') || document.querySelector('dialog[open],.schedule-tip,.dep-hint'))return
        const box=el.getBoundingClientRect()
        const tip=document.createElement('div')
        tip.className='axis-hint'
        tip.role='tooltip'
        tip.textContent=text
        document.body.append(tip)
        hint=tip
        const x=plan?e.clientX:box.left+box.width/2
        const top=box.top-tip.offsetHeight-9
        tip.style.left=Math.max(8,Math.min(innerWidth-tip.offsetWidth-8,x-tip.offsetWidth/2))+'px'
        tip.style.top=(top<8?box.bottom+9:top)+'px'
      },plan?270:480)
    }
    window.addEventListener('pointerover',hover,options)
    window.addEventListener('pointerout',e=>{
      if(target && !(e.relatedTarget instanceof Node && target.contains(e.relatedTarget)))clear()
    },options)
    // A final scroll event may follow pointerover when a virtual row settles.
    // Keep the timer and recheck :hover at expiry, dismiss an already visible tip.
    window.addEventListener('scroll',()=>{if(hint)clear()},options)
    for(const type of ['blur','pointerdown','keydown','resize'])window.addEventListener(type,clear,options)
    window.addEventListener('keydown',keyboard,options)
    return ()=>{controller.abort();clear();clearExit()}
  },[])
}
let toastTimer=0
export function notifySaved(message:string){
  clearTimeout(toastTimer)
  document.querySelector('.axis-toast')?.remove()
  const toast=document.createElement('div')
  toast.role='status'
  toast.className='axis-toast'
  toast.textContent=message
  document.body.append(toast)
  toastTimer=window.setTimeout(()=>{
    toast.classList.add('closing')
    toastTimer=window.setTimeout(()=>toast.remove(),reduced()?0:150)
  },3300)
}
