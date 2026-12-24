import { useEffect, useState } from 'react'

/** Takes files that are dropped anywhere on the page. Tells while some are over it. */
export function useFileDrop(onDrop?: (files: File[]) => void) {
  const [dragging, setDragging] = useState(false)
  useEffect(() => {
    if (!onDrop) return
    const carries = (event: DragEvent) =>
      event.dataTransfer?.types.includes('Files') &&
      !document.querySelector('dialog[open]')
    const over = (event: DragEvent) => {
      if (!carries(event)) return
      event.preventDefault()
      setDragging(true)
    }
    const leave = (event: DragEvent) => {
      // Null once the pointer is outside the window.
      if (!event.relatedTarget) setDragging(false)
    }
    const drop = (event: DragEvent) => {
      if (!carries(event)) return
      event.preventDefault()
      setDragging(false)
      onDrop([...(event.dataTransfer?.files ?? [])])
    }
    window.addEventListener('dragover', over)
    window.addEventListener('dragleave', leave)
    window.addEventListener('drop', drop)
    return () => {
      window.removeEventListener('dragover', over)
      window.removeEventListener('dragleave', leave)
      window.removeEventListener('drop', drop)
    }
  }, [onDrop])
  return dragging
}
