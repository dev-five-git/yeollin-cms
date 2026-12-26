import type { Locale } from '@/lib/locale'
import { asSubject, asTopic, listed, listedInEnglish } from '@/lib/particles'
import type { RestoreProgress } from '@/lib/restore'

import type { Backup, DownloadReason, RoomNeeded } from './api'
import { isHardlyAny, roomOf, sizeOf } from './size'

const TEXT = {
  en: {
    actions: 'Actions',
    busy: 'Wait until the other backup is done.',
    cancel: 'Cancel',
    close: 'Close',
    damaged: {
      badge: 'Damaged',
      refused:
        'The files of this backup are damaged, so it cannot be downloaded or restored.',
    },
    delete: {
      confirm: 'Delete',
      done: 'The backup has been deleted.',
      failed: 'Could not delete the backup. Try again.',
      label: 'Delete',
      labelOf: (time: string) => `Delete the backup of ${time}`,
      last: 'No backup is left then.',
      note: 'You cannot go back to this backup anymore. This cannot be undone.',
      onlyHere: {
        damaged: 'The backup is damaged and cannot be downloaded.',
        download: 'Download it before you delete it, unless you already have.',
        title: 'Records that could not be kept are only in this backup',
        what: (what: string[]) => `${capital(listedInEnglish(what))}.`,
      },
      room: (bytes: number) =>
        isHardlyAny(bytes)
          ? 'Deleting it frees up almost nothing.'
          : `Deleting it frees up about ${sizeOf(bytes)}.`,
      shared: 'Uploaded files stay, as other backups use them too.',
      sharedWithSite: 'Uploaded files stay, as the site uses them.',
      title: 'Delete the backup?',
    },
    download: {
      amount: (time: string, size: string) => `the backup of ${time} (${size})`,
      label: 'Download',
      labelOf: (time: string) => `Download the backup of ${time}`,
      note: 'It holds the personal data of every member, so the activity log keeps the reason. The file does not go away by itself, so delete it once you are done.',
      reasons: {
        move: 'Moving to another server',
        keep: 'Keeping it somewhere else',
        other: 'Other',
      } satisfies Record<DownloadReason, string>,
    },
    empty: 'No backups yet',
    failed: {
      again: {
        folder:
          'The folder for backups could not be used, but it can be now. The next automatic backup tries again.',
        noRoom:
          'There was not enough room, but there is now. The next automatic backup tries again.',
        other:
          'Press [Back up now], and look into the log of the server if that fails too.',
      },
      last: (time?: string) =>
        time
          ? `The last one that worked was at ${time}.`
          : 'None has worked yet.',
      title: (count: number) =>
        count === 1
          ? 'The automatic backup has failed'
          : `The automatic backup has failed ${count} times`,
    },
    folder: {
      counted: (count: number, time?: string) =>
        `The automatic backup has failed ${count} ${count === 1 ? 'time' : 'times'}, and ${time ? `the last one that worked was at ${time}` : 'none has worked yet'}.`,
      missing: {
        off: 'The disk for backups is not there.',
        text: (path: string) =>
          `Check that the disk is connected to the server, and that the folder (${path}) is still there. The backups come back once it is connected again.`,
        title: 'The disk for backups is not there',
      },
      ofAnother: {
        off: 'Another server uses this folder for its backups.',
        text: 'Backups have stopped, so that the servers do not delete those of each other. Set YEOLLIN_BACKUP_DIR to a folder that only this server uses, and start the server again. To go back to a backup of the old server, use the command on the server.',
        title: 'Another server uses this folder for its backups',
      },
      refused: {
        off: 'The server cannot use the folder for backups.',
        text: (path: string) =>
          `Give the account that runs the server read and write access to the folder (${path}). Backups work right after that, without starting the server again. If it has access already, check whether the disk or the settings of the server make the folder read-only.`,
        title: 'The server cannot use the folder for backups',
      },
    },
    kinds: {
      automatic: 'Automatic',
      beforeRestore: 'Pre-restore',
      manual: 'Manual',
    } satisfies Record<Backup['kind'], string>,
    list: {
      goesOn: 'Deleted on',
      goesOnShort: (day: null | string) =>
        day ? `deleted on ${day}` : 'deleted after the next one that works',
      later: 'After the next one that works',
      made: 'Backed up at',
      kind: 'Type',
      kept: (count?: number) =>
        count
          ? `The latest ${count} automatic backups stay, and none stays for more than 30 days.`
          : 'Backups stay for 30 days.',
      notLoaded: 'Could not load the backups',
      place: {
        apart:
          'They are on another disk of this server. If the whole server is lost, they are lost too, so download one now and then and keep it somewhere else.',
        same: 'They are on this server. If its disk breaks, they are lost too, so download one now and then and keep it somewhere else.',
      },
      restored:
        'To go back to a downloaded backup, use the command on the server.',
      size: 'Size (database + files)',
      title: 'Backups',
      total: (count: number) => `${count.toLocaleString()} total`,
    },
    make: {
      done: 'The backup has been made.',
      failed: 'Could not make a backup. Try again.',
      going: {
        text: 'This can take a few minutes if there are many files. It goes on if you leave this page.',
        title: 'Making a backup',
      },
      label: 'Back up now',
      making: 'Backing up',
      noRoom: 'There is not enough room for a backup',
    },
    none: {
      text: 'All backups are damaged. Make a new one with [Back up now], and check whether the disk of the server is all right.',
      title: 'There is no backup to go back to',
    },
    aftermath: {
      damaged: (what: string[]) =>
        `${asBefore(what)} at the time of the backup, and the 'pre-restore' backup is damaged.`,
      gone: {
        nothingLost:
          'Nobody can go back to what was there before the restore. All records from after the backup are here.',
        text: (what: string[]) =>
          `${asBefore(what)} at the time of the backup, and no 'pre-restore' backup could be made.`,
        title: 'Records from after the backup are lost',
        titleOfBackup: "The 'pre-restore' backup could not be made",
      },
      kept: {
        text: (what: string[], day?: string) =>
          `${asBefore(what)} at the time of the backup. The 'pre-restore' backup still has them, so download it${day ? ` before it is deleted on ${day}` : ''}.`,
        title: 'Records from after the backup could not be kept',
      },
      waits: {
        lost: (what: string[]) =>
          `${asBefore(what)} at the time of the backup.`,
        noFolder: (day: string) =>
          `What was there before the restore is still on the server. The backup is made by itself once the server can use the folder again, and no other backup can be restored until then. If it cannot be made, this data is deleted after ${day}.`,
        text: (isApart: boolean, day: string) =>
          `What was there before the restore is still on the server. ${isApart ? 'Check the disk for backups and its free space.' : 'Check the free space of the server.'} The backup is made by itself once that works, and no other backup can be restored until then. If it cannot be made, this data is deleted after ${day}.`,
        title: "The 'pre-restore' backup is not made yet",
      },
    },
    restore: {
      another: {
        text: (what: string[]) =>
          `What was erased on that server after this backup can come back: ${listedInEnglish(what)}. If that server still works, make a new backup there and bring that one.`,
        title: 'Another server has made this backup',
      },
      api: {
        text: 'The public API stops too. Do this when there are few visitors.',
        title: 'The site may not show its content during the restore',
      },
      asBackup: (time: string, size: string) => `Backup of ${time} · ${size}`,
      check: 'I know that everything is replaced',
      checkKey: 'I know that everything is replaced, and how to sign in',
      checking: 'Checking',
      checkingNote:
        'Checking whether the backup is damaged. This can take a few minutes if there are many files.',
      confirm: 'Restore',
      damaged: {
        text: 'Nothing has changed. Choose another backup from the list.',
        title: 'The files of this backup are damaged',
      },
      erased: (what: string[]) =>
        `What was erased after this backup does not come back: ${listedInEnglish(what)}.`,
      failed: 'Could not begin with the restore. Try again.',
      failedCheck: 'Could not check the backup. Try again.',
      key: {
        effects: 'If you go on',
        text: 'If you know the old JWT_SECRET, cancel, set it on the server, start the server again, and restore then. None of the following happens in that case.',
        title:
          'The server has another signing key than at the time of the backup',
      },
      label: 'Restore',
      labelOf: (time: string) => `Restore the backup of ${time}`,
      missing: {
        personal:
          'Their data stays, but nobody sees it, and it is not erased once its period is over. It is better to restore on a server that has them.',
        plain: 'Their data stays, but nobody sees it.',
        title: (names: string[]) =>
          `Not on this server: ${listedInEnglish(names)}`,
      },
      newer: {
        text: 'Upgrade the server to the version of the backup or a newer one, and restore then. Nothing has changed.',
        title: 'A newer version of the server has made this backup',
      },
      noRoom: 'There is not enough room for a restore',
      refused: 'This backup cannot be restored',
      replaced:
        "The backup replaces all data and uploaded files. What is there now stays as a 'pre-restore' backup, so you can take this back within 30 days.",
      signIn:
        'Everyone is signed out at the end. Administrators, passwords, and roles are those of the backup too, so sign in again and check them.',
      title: 'Go back to this backup?',
      waits: {
        text: (isApart: boolean) =>
          `Restoring now would delete it. ${isApart ? 'Check the disk for backups and its free space, and try again.' : 'Check the free space of the server, and try again.'}`,
        title: 'What was there before the last restore has no backup yet',
        titleOfDialog: 'No backup can be restored now',
      },
      unable:
        'This server runs on Windows, where the page cannot restore a backup.',
    },
    restoreFailed: {
      reading:
        'There was an error while reading the backup. Nothing has changed. Try again, or choose another backup.',
      starting:
        'The server did not start with the backup, so everything is as it was. Choose another backup.',
      title: 'Could not restore the backup',
    },
    restoring: {
      maintenance: {
        text: 'Everyone else is signed out, and nobody can sign in until it is done. It goes on if you close this window.',
        title: 'The admin is under maintenance',
      },
      note: (time: string) =>
        `Going back to the backup of ${time}. All administrators sign in again at the end.`,
      steps: {
        checking: 'Checking the backup',
        database: 'Bringing back the database',
        files: 'Bringing back uploaded files',
        starting: 'Starting the server again',
      } satisfies Record<RestoreProgress['step'], string>,
      title: 'Restoring',
    },
    room: {
      amounts: (room: RoomNeeded) => {
        const { free, needed } = roomOf(room)
        return `Needed: ${needed} · Free: ${free}`
      },
      amountsInText: (room: RoomNeeded) => {
        const { free, needed } = roomOf(room)
        return `It needs ${needed}, and ${free} are free.`
      },
      enlarge: {
        backups: 'Enlarge the disk for backups.',
        site: 'Enlarge the disk of the server.',
      },
      enlargeFirst: {
        backups: 'Enlarge the disk for backups and try again.',
        site: 'Enlarge the disk of the server and try again. 1GB always stays free, so that the site does not stop.',
      },
      frees: (bytes: number) =>
        isHardlyAny(bytes)
          ? 'Deleting all backups but the latest frees up almost nothing.'
          : `Deleting all backups but the latest frees up about ${sizeOf(bytes)}.`,
      title: {
        backups: 'The disk for backups is too full',
        site: 'The disk of the server is too full',
      },
    },
    schedule: {
      count: 'How many to keep',
      countHelp: 'The oldest ones go first',
      counted: (count: number) => `${count} backups`,
      daily: 'Every day at 04:00',
      failed: 'Could not save. Try again.',
      frequency: 'When',
      frequencyHelp: 'After personal data is erased',
      keep: (count?: number) =>
        count ? `The latest ${count} · up to 30 days` : 'Up to 30 days',
      kept: 'Kept',
      label: 'Settings',
      labelOf: 'Settings of the automatic backup',
      last: 'Last success',
      note: 'With a smaller number, older ones go after the next automatic backup has worked. Whatever the number, a backup goes once it is 30 days old.',
      off: 'Off',
      offAlert: {
        text: 'The backups that you have go once they are 30 days old. After that, make them yourself with [Back up now].',
        title: 'In 30 days there may be no backup left',
      },
      save: 'Save',
      saved: 'Saved.',
      title: 'Automatic backup',
    },
    title: 'Backup & restore',
  },
  ko: {
    actions: '작업',
    busy: '다른 백업 작업이 끝난 뒤 다시 하세요.',
    cancel: '취소',
    close: '닫기',
    damaged: {
      badge: '망가짐',
      refused: '백업 파일이 망가져 내려받거나 복원할 수 없습니다.',
    },
    delete: {
      confirm: '삭제',
      done: '백업을 삭제했습니다.',
      failed: '백업을 삭제하지 못했습니다. 다시 시도하세요.',
      label: '삭제',
      labelOf: (time: string) => `${time} 백업 삭제`,
      last: '남은 백업이 없어집니다.',
      note: '이 백업으로는 더 이상 복원할 수 없습니다. 되돌릴 수 없습니다.',
      onlyHere: {
        damaged: '백업이 망가져 내려받을 수 없습니다.',
        download: '내려받아 두지 않았으면 삭제하기 전에 내려받으세요.',
        title: '옮기지 못한 기록이 이 백업에만 있습니다',
        what: (what: string[]) => `${listed(what)}입니다.`,
      },
      room: (bytes: number) =>
        isHardlyAny(bytes)
          ? '지워도 거의 비워지지 않습니다.'
          : `지우면 약 ${sizeOf(bytes)}가 비워집니다.`,
      shared: '올린 파일은 다른 백업과 함께 쓰고 있어 남습니다.',
      sharedWithSite: '올린 파일은 사이트에서 쓰고 있어 남습니다.',
      title: '백업을 삭제할까요?',
    },
    download: {
      amount: (time: string, size: string) => `${time} 백업(${size})`,
      label: '내려받기',
      labelOf: (time: string) => `${time} 백업 내려받기`,
      note: '모든 회원의 개인정보가 들어 있어 사유를 활동 기록에 남깁니다. 받은 파일은 저절로 지워지지 않으니, 다 쓰면 직접 지우세요.',
      reasons: {
        move: '서버 옮기기',
        keep: '따로 보관',
        other: '기타',
      } satisfies Record<DownloadReason, string>,
    },
    empty: '아직 백업이 없습니다',
    failed: {
      again: {
        folder:
          '백업 폴더를 쓸 수 없었지만 지금은 쓸 수 있습니다. 다음 자동 백업 때 다시 합니다.',
        noRoom:
          '빈 공간이 모자랐지만 지금은 넉넉합니다. 다음 자동 백업 때 다시 합니다.',
        other:
          '[지금 백업]을 눌러 보고, 그래도 안 되면 서버의 로그를 확인하세요.',
      },
      last: (time?: string) =>
        time ? `마지막 성공은 ${time}입니다.` : '아직 성공한 적이 없습니다.',
      title: (count: number) => `자동 백업이 ${count}번 실패했습니다`,
    },
    folder: {
      counted: (count: number, time?: string) =>
        `자동 백업은 ${count}번 실패했고, ${time ? `마지막 성공은 ${time}입니다` : '아직 성공한 적이 없습니다'}.`,
      missing: {
        off: '백업을 저장할 디스크를 찾을 수 없습니다.',
        text: (path: string) =>
          `디스크가 서버에 연결되어 있는지, 폴더(${path})가 그대로 있는지 확인하세요. 다시 연결하면 백업 목록도 돌아옵니다.`,
        title: '백업을 저장할 디스크를 찾을 수 없습니다',
      },
      ofAnother: {
        off: '다른 서버가 쓰는 백업 폴더입니다.',
        text: '서로의 백업을 지우지 않도록 백업을 멈췄습니다. YEOLLIN_BACKUP_DIR에 이 서버만 쓰는 폴더를 적고 서버를 다시 켜세요. 예전 서버의 백업을 복원하려면 서버에서 명령으로 하세요.',
        title: '다른 서버가 쓰는 백업 폴더입니다',
      },
      refused: {
        off: '서버가 백업 폴더를 쓸 수 없습니다.',
        text: (path: string) =>
          `서버를 실행하는 계정에 폴더(${path})의 읽기와 쓰기 권한을 주세요. 권한을 주면 서버를 다시 켜지 않아도 바로 백업할 수 있습니다. 권한이 있는데도 안 되면 디스크나 서버 설정에서 폴더가 읽기 전용인지 확인하세요.`,
        title: '서버가 백업 폴더를 쓸 수 없습니다',
      },
    },
    kinds: {
      automatic: '자동',
      beforeRestore: '복원 직전',
      manual: '수동',
    } satisfies Record<Backup['kind'], string>,
    list: {
      goesOn: '삭제 예정일',
      goesOnShort: (day: null | string) =>
        day ? `${day} 삭제 예정` : '다음 성공 뒤 삭제',
      later: '다음 성공 뒤',
      made: '백업 일시',
      kind: '종류',
      kept: (count?: number) =>
        count
          ? `자동 백업은 최근 ${count}개까지, 모든 백업은 만든 지 30일까지 보관합니다.`
          : '백업은 만든 지 30일까지 보관합니다.',
      notLoaded: '백업 목록을 불러오지 못했습니다',
      place: {
        apart:
          '백업은 이 서버의 다른 디스크에 저장됩니다. 서버를 통째로 잃으면 함께 사라지니, 가끔 내려받아 다른 곳에 보관하세요.',
        same: '백업은 이 서버에 저장되어 디스크가 고장 나면 함께 사라지니, 가끔 내려받아 다른 곳에 보관하세요.',
      },
      restored: '내려받은 백업은 서버에서 명령으로 복원합니다.',
      size: '크기 (DB + 올린 파일)',
      title: '백업 목록',
      total: (count: number) => `총 ${count.toLocaleString()}개`,
    },
    make: {
      done: '백업했습니다.',
      failed: '백업하지 못했습니다. 다시 시도하세요.',
      going: {
        text: '올린 파일이 많으면 몇 분 걸릴 수 있습니다. 다른 화면으로 가도 계속됩니다.',
        title: '백업하고 있습니다',
      },
      label: '지금 백업',
      making: '백업하는 중',
      noRoom: '지금은 백업할 수 없습니다',
    },
    none: {
      text: '저장된 백업이 모두 망가졌습니다. [지금 백업]으로 새로 만드세요. 서버의 디스크에 문제가 없는지도 확인하세요.',
      title: '복원할 수 있는 백업이 없습니다',
    },
    aftermath: {
      damaged: (what: string[]) =>
        `${asSubject(listed(what))} 백업할 때로 돌아갔고, '복원 직전' 백업도 망가졌습니다.`,
      gone: {
        nothingLost:
          '복원하기 전으로는 되돌릴 수 없습니다. 기록은 모두 옮겼습니다.',
        text: (what: string[]) =>
          `${asSubject(listed(what))} 백업할 때로 돌아갔고, '복원 직전' 백업도 만들지 못했습니다.`,
        title: '백업한 뒤의 기록을 되살릴 수 없습니다',
        titleOfBackup: "'복원 직전' 백업을 만들지 못했습니다",
      },
      kept: {
        text: (what: string[], day?: string) =>
          `${asSubject(listed(what))} 백업할 때로 돌아갔습니다. '복원 직전' 백업에는 남아 있으니, ${day ? `지워지는 ${day} 전에 ` : ''}내려받아 보관하세요.`,
        title: '백업한 뒤의 기록을 옮기지 못했습니다',
      },
      waits: {
        lost: (what: string[]) =>
          `${asSubject(listed(what))} 백업할 때로 돌아갔습니다.`,
        noFolder: (day: string) =>
          `복원하기 전의 데이터는 서버에 남아 있습니다. 백업 폴더를 다시 쓸 수 있게 되면 저절로 만들고, 그 전에는 다른 백업으로 복원할 수 없습니다. 만들지 못한 채 ${asSubject(day)} 지나면 이 데이터를 지웁니다.`,
        text: (isApart: boolean, day: string) =>
          `복원하기 전의 데이터는 서버에 남아 있습니다. ${isApart ? '백업 디스크의 연결과 빈 공간을' : '서버의 빈 공간을'} 확인하세요. 해결되면 저절로 만들고, 그 전에는 다른 백업으로 복원할 수 없습니다. 만들지 못한 채 ${asSubject(day)} 지나면 이 데이터를 지웁니다.`,
        title: "'복원 직전' 백업을 아직 만들지 못했습니다",
      },
    },
    restore: {
      another: {
        text: (what: string[]) =>
          `이 백업 뒤에 그 서버에서 ${asTopic(listed(what))} 되살아날 수 있습니다. 그 서버를 아직 쓸 수 있으면 새로 백업해서 가져오세요.`,
        title: '다른 서버에서 만든 백업입니다',
      },
      api: {
        text: '공개 API도 함께 멈춥니다. 방문자가 적은 시간에 하세요.',
        title: '복원하는 동안 고객사 사이트의 내용이 나오지 않을 수 있습니다',
      },
      asBackup: (time: string, size: string) => `${time} 백업 · ${size}`,
      check: '덮어쓰는 것을 확인했습니다',
      checkKey: '덮어쓰는 것과 로그인 방법을 확인했습니다',
      checking: '확인하는 중',
      checkingNote:
        '백업이 망가지지 않았는지 확인하고 있습니다. 올린 파일이 많으면 몇 분 걸릴 수 있습니다.',
      confirm: '복원',
      damaged: {
        text: '지금 데이터는 바뀌지 않았습니다. 목록에서 다른 백업을 고르세요.',
        title: '백업 파일이 망가졌습니다',
      },
      erased: (what: string[]) =>
        `이 백업 뒤에 ${asTopic(listed(what))} 되살아나지 않도록 다시 지웁니다.`,
      failed: '복원을 시작하지 못했습니다. 다시 시도하세요.',
      failedCheck: '백업을 확인하지 못했습니다. 다시 시도하세요.',
      key: {
        effects: '그대로 복원하면',
        text: '예전 JWT_SECRET 값을 알면 취소하고, 서버에 그 값을 넣어 다시 켠 뒤 복원하세요. 그러면 아래 일이 생기지 않습니다.',
        title: '서버의 비밀 키가 백업할 때와 다릅니다',
      },
      label: '복원',
      labelOf: (time: string) => `${time} 백업으로 복원`,
      missing: {
        personal:
          '자료는 남지만 화면에 나오지 않고, 보관 기간이 지나도 파기되지 않습니다. 이 플러그인을 넣어 조립한 서버에서 복원하는 것을 권합니다.',
        plain: '자료는 남지만 화면에 나오지 않습니다.',
        title: (names: string[]) =>
          `이 서버에 없는 플러그인: ${names.join(', ')}`,
      },
      newer: {
        text: '서버를 백업할 때의 버전이나 그보다 새 버전으로 올린 뒤 복원하세요. 지금 데이터는 바뀌지 않았습니다.',
        title: '서버보다 새 버전에서 만든 백업입니다',
      },
      noRoom: '지금은 복원할 수 없습니다',
      refused: '이 백업은 복원할 수 없습니다',
      replaced:
        "지금의 데이터와 올린 파일이 모두 이 백업 내용으로 바뀝니다. 지금 데이터는 '복원 직전' 백업으로 남아, 30일 안에는 되돌릴 수 있습니다.",
      signIn:
        '끝나면 모두 로그아웃됩니다. 백업한 뒤에 지운 관리자 계정과 바꾼 비밀번호, 역할도 예전으로 돌아가니, 다시 로그인해서 관리자 계정을 확인하세요.',
      title: '이 백업으로 복원할까요?',
      unable: 'Windows 서버에서는 화면에서 복원할 수 없습니다.',
      waits: {
        text: (isApart: boolean) =>
          `지금 복원하면 그 데이터가 사라집니다. ${isApart ? '백업 디스크의 연결과 빈 공간을' : '서버의 빈 공간을'} 확인한 뒤 다시 하세요.`,
        title: '앞서 복원하기 전의 데이터를 아직 백업하지 못했습니다',
        titleOfDialog: '지금은 복원할 수 없습니다',
      },
    },
    restoreFailed: {
      reading:
        '백업 파일을 읽는 중 오류가 났습니다. 현재 데이터는 바뀌지 않았습니다. 다시 시도하거나 다른 백업을 고르세요.',
      starting:
        '서버가 이 백업으로 켜지지 않아 이전 데이터로 되돌렸습니다. 다른 백업을 고르세요.',
      title: '복원하지 못했습니다',
    },
    restoring: {
      maintenance: {
        text: '다른 관리자는 로그아웃되었고, 복원이 끝날 때까지 들어올 수 없습니다. 창을 닫아도 복원은 계속됩니다.',
        title: 'Admin은 점검 상태입니다',
      },
      note: (time: string) =>
        `${time} 백업으로 되돌리고 있습니다. 끝나면 모든 관리자가 다시 로그인합니다.`,
      steps: {
        checking: '백업을 확인하는 중',
        database: 'DB 되돌리는 중',
        files: '올린 파일 되돌리는 중',
        starting: '서버를 다시 켜는 중',
      } satisfies Record<RestoreProgress['step'], string>,
      title: '복원하는 중입니다',
    },
    room: {
      amounts: (room: RoomNeeded) => {
        const { free, needed } = roomOf(room)
        return `필요한 크기 ${needed} · 남은 크기 ${free}`
      },
      amountsInText: (room: RoomNeeded) => {
        const { free, needed } = roomOf(room)
        return `필요한 크기 ${needed}, 남은 크기 ${free}입니다.`
      },
      enlarge: {
        backups: '백업 디스크의 공간을 늘리세요.',
        site: '서버의 공간을 늘리세요.',
      },
      enlargeFirst: {
        backups: '백업 디스크의 공간을 늘린 뒤 다시 하세요.',
        site: '서버의 공간을 늘린 뒤 다시 하세요. 사이트가 멈추지 않도록 1GB는 늘 비워 둡니다.',
      },
      frees: (bytes: number) =>
        isHardlyAny(bytes)
          ? '가장 최근 백업만 남기고 모두 지워도 거의 비워지지 않습니다.'
          : `가장 최근 백업만 남기고 모두 지우면 약 ${sizeOf(bytes)}가 비워집니다.`,
      title: {
        backups: '백업 디스크의 빈 공간이 모자랍니다',
        site: '서버의 빈 공간이 모자랍니다',
      },
    },
    schedule: {
      count: '보관 개수',
      countHelp: '넘으면 오래된 것부터 지웁니다',
      counted: (count: number) => `${count}개`,
      daily: '매일 04:00',
      failed: '저장하지 못했습니다. 다시 시도하세요.',
      frequency: '주기',
      frequencyHelp: '개인정보 파기를 마친 뒤 백업합니다',
      keep: (count?: number) =>
        count ? `최근 ${count}개 · 만든 지 30일까지` : '만든 지 30일까지',
      kept: '보관',
      label: '설정',
      labelOf: '자동 백업 설정',
      last: '마지막 성공',
      note: '개수를 줄여도 바로 지우지 않고, 다음 자동 백업이 성공한 뒤에 지웁니다. 만든 지 30일이 지난 백업은 개수와 관계없이 지웁니다.',
      off: '사용 안 함',
      offAlert: {
        text: '지금 있는 백업은 만든 지 30일이 지나면 지웁니다. 끈 뒤에는 [지금 백업]으로 직접 백업하세요.',
        title: '30일 뒤에는 백업이 하나도 없을 수 있습니다',
      },
      save: '저장',
      saved: '저장했습니다.',
      title: '자동 백업',
    },
    title: '백업·복원',
  },
}

export type BackupText = (typeof TEXT)[Locale]

/** A sentence begins with a capital letter, whatever a plugin calls its records. */
const capital = (words: string) =>
  words.charAt(0).toUpperCase() + words.slice(1)

/** The activity log is as it was, or The activity log and withdrawn consent are as they were */
function asBefore(what: string[]) {
  const words = capital(listedInEnglish(what))
  return `${words} ${what.length === 1 ? 'is as it was' : 'are as they were'}`
}

export const backupText = (locale: Locale): BackupText => TEXT[locale]
