# Writes OUT with the git commit the sources come from. The updater compares it with the commit of the latest
# release tag, so any build of the released sources counts as up to date. The file is rewritten only when the
# commit changes, so a normal rebuild recompiles nothing.
set(commit "")
if(GIT)
    execute_process(COMMAND "${GIT}" -C "${SRC}" rev-parse HEAD
                    OUTPUT_VARIABLE commit OUTPUT_STRIP_TRAILING_WHITESPACE ERROR_QUIET RESULT_VARIABLE rc)
    if(NOT rc EQUAL 0 OR NOT commit MATCHES "^[0-9a-f]+$")
        set(commit "")
    endif()
endif()
set(text "#pragma once\n#define NIER_TRAINER_COMMIT \"${commit}\"\n")
set(old "")
if(EXISTS "${OUT}")
    file(READ "${OUT}" old)
endif()
if(NOT old STREQUAL text)
    file(WRITE "${OUT}" "${text}")
endif()
