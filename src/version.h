#pragma once

#define NIER_TRAINER_VERSION "1.0.0"
#define NIER_TRAINER_VERSION_W L"1.0.0"
#define NIER_TRAINER_VERSION_RC 1, 0, 0, 0

// GitHub repository whose releases the updater checks ("owner/name").
#ifndef NIER_TRAINER_REPO
#define NIER_TRAINER_REPO "copypastedusername/NierTrainer"
#endif
// Release asset the updater downloads.
#ifndef NIER_TRAINER_ASSET
#define NIER_TRAINER_ASSET "NierTrainer.exe"
#endif
