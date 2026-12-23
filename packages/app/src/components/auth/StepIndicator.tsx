import { Box, Center, Flex, Text } from '@devup-ui/react'
import { CheckIcon } from '@phosphor-icons/react/dist/ssr/Check'

/** Numbered progress. Steps before `current` are done. */
export function StepIndicator({
  current,
  label,
  steps,
}: {
  current: number
  label: string
  steps: string[]
}) {
  return (
    <Flex
      alignItems="center"
      aria-label={label}
      as="ol"
      flexWrap="wrap"
      gap="8px"
      listStyle="none"
      m="0"
      p="0"
    >
      {steps.map((step, index) => {
        const done = index < current
        const active = index === current
        return (
          <Flex
            key={step}
            alignItems="center"
            aria-current={active ? 'step' : undefined}
            as="li"
            gap="8px"
          >
            {index > 0 && (
              <Box
                aria-hidden="true"
                bg="$border"
                h="1px"
                w={['16px', '20px']}
              />
            )}
            <Flex alignItems="center" gap="6px">
              <Center
                aria-hidden="true"
                bg={done || active ? '$primary' : '$gray100'}
                border="solid 1px"
                borderColor={done || active ? '$primary' : '$border'}
                borderRadius="12px"
                boxSize="24px"
                color={done || active ? '#FFF' : '$caption'}
                flexShrink={0}
                typography="caption600"
              >
                {done ? <CheckIcon size={14} weight="bold" /> : index + 1}
              </Center>
              <Text
                color={active ? '$title' : '$caption'}
                typography={active ? 'caption600' : 'caption'}
                whiteSpace="nowrap"
              >
                {step}
              </Text>
            </Flex>
          </Flex>
        )
      })}
    </Flex>
  )
}
