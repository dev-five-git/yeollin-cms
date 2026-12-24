import { MediaLibrary } from '@/components/media/MediaLibrary'
import { readMenu } from '@/lib/menu-file'

export default async function MediaPage() {
  return <MediaLibrary menu={await readMenu()} />
}
