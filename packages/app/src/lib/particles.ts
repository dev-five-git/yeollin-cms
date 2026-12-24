/** Whether the last syllable of a Korean word ends in a consonant. */
function endsInConsonant(word: string) {
  const code = word.charCodeAt(word.length - 1) - 0xac00
  return code >= 0 && code < 11_172 && code % 28 > 0
}

/** 미디어를, 폼을 */
export const asObject = (word: string) =>
  `${word}${endsInConsonant(word) ? '을' : '를'}`

/** 대시보드로, 첫 화면으로 */
export const toward = (word: string) =>
  `${word}${endsInConsonant(word) ? '으로' : '로'}`

/** 브랜딩과 언어 */
export const listed = (words: string[]) =>
  words
    .map((word, index) =>
      index === words.length - 1
        ? word
        : index === words.length - 2
          ? `${word}${endsInConsonant(word) ? '과' : '와'} `
          : `${word}, `,
    )
    .join('')
