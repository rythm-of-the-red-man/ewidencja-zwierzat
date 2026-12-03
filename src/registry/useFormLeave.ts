import { nextTick, ref } from 'vue'

/** Keeps the destination only for the current attempt to leave this form. */
export function useFormLeave(
  isDirty: () => boolean,
  isBusy: () => boolean,
  goBack: () => void,
  beforeLeave?: () => void,
) {
  const confirmLeave = ref(false)
  let trigger: HTMLElement | null = null
  let destination: (() => void) | undefined

  function requestLeave(from?: HTMLElement | null, proceed = goBack) {
    if (isBusy() || confirmLeave.value) return
    beforeLeave?.()
    if (!isDirty()) {
      proceed()
      return
    }
    trigger = from ?? null
    destination = proceed
    confirmLeave.value = true
  }

  async function keepEditing() {
    const restoreFocus = trigger
    trigger = null
    destination = undefined
    confirmLeave.value = false
    await nextTick()
    restoreFocus?.focus()
  }

  function discard() {
    const proceed = destination
    trigger = null
    destination = undefined
    confirmLeave.value = false
    proceed?.()
  }

  return { confirmLeave, requestLeave, keepEditing, discard }
}
