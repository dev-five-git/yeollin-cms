import { Center, Flex, Text } from '@devup-ui/react'
import { Fragment } from 'react'

/** Where someone is on the way to new members. Figma: 292:153684. */
export function ImportSteps({ names, now }: { names: string[]; now: number }) {
  return (
    <Flex
      alignItems="center"
      as="ol"
      flexWrap="wrap"
      gap="8px"
      listStyle="none"
      m="0"
      p="0"
    >
      {names.map((name, index) => {
        const current = index === now
        return (
          <Fragment key={name}>
            {index > 0 && (
              <Flex
                aria-hidden="true"
                as="li"
                bg="$border"
                h="1px"
                w={['10px', '24px']}
              />
            )}
            <Flex
              alignItems="center"
              aria-current={current ? 'step' : undefined}
              as="li"
              gap="6px"
            >
              <Center
                aria-hidden="true"
                bg={current ? '$primary' : '$gray200'}
                borderRadius="12px"
                boxSize="24px"
                color={current ? '#FFF' : '$text'}
                flexShrink={0}
                typography="caption600"
              >
                {index + 1}
              </Center>
              <Text
                color={current ? '$title' : '$caption'}
                typography={current ? 'body600' : 'body'}
                whiteSpace="nowrap"
              >
                {name}
              </Text>
            </Flex>
          </Fragment>
        )
      })}
    </Flex>
  )
}
