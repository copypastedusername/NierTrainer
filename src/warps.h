#pragma once
// Built-in teleport points: world coordinates {X, height, Z} (player +0x50), independent of the game build.
//  - kLocations: the game's own fast-travel arrival points ("ファストトラベル出現位置" entries in core_hap.pak),
//    checked in the live game: the player lands on the ground at every one.
//  - kRedDots / kAEnding: speedrun practice warps from NAPT 1.2 (aloyark). NAPT wrote X to +50, its "Y" to +58
//    and its "Z" (height) to +54, so here pos = {+50, +54, +58}. Places come from NAPT's screenshots, the NieR
//    speedrunning wiki and the coordinates; the names are the runners' own jargon.

#include "game.h"

namespace warps {

struct Warp {
    const char* en;      // title
    const char* ru;
    const char* hintEn;  // where it is / what it is for
    const char* hintRu;
    game::Vec3 pos;
};

inline constexpr Warp kLocations[] = {
    {"Resistance Camp", "Лагерь Сопротивления", "Access point", "Точка доступа", {242.7f, 9.4f, 671.9f}},
    {"City Ruins", "Руины города", "Centre, access point", "Центр, точка доступа", {-9.7f, 1.7f, 330.4f}},
    {"City Ruins: rooftop", "Руины города: крыша", "Where you first land in the city", "Место первой высадки в городе", {-106.9f, 61.3f, 664.1f}},
    {"Commercial Facility", "Торговый центр", "City Ruins, access point", "Руины города, точка доступа", {97.9f, 0.7f, 91.2f}},
    {"Abandoned Factory", "Заброшенный завод", "Entrance", "Вход", {-435.7f, -19.0f, 619.4f}},
    {"Pascal's Village", "Деревня Паскаля", "Access point", "Точка доступа", {467.7f, 11.1f, -37.1f}},
    {"Flooded City", "Затопленный город", "Access point", "Точка доступа", {468.9f, -62.3f, 633.5f}},
    {"Desert: camp", "Пустыня: лагерь", "Entrance, access point", "Вход, точка доступа", {-178.1f, 11.7f, 21.3f}},
    {"Desert: oasis", "Пустыня: оазис", "Access point", "Точка доступа", {-891.9f, -10.6f, -73.4f}},
    {"Desert: depths", "Пустыня: глубина", "Access point deep in the desert", "Точка доступа в глубине пустыни", {-1014.6f, -4.4f, -549.1f}},
    {"Housing Complex", "Жилой комплекс", "Desert, access point", "Пустыня, точка доступа", {-109.3f, -83.9f, -815.2f}},
    {"Forest Zone", "Лесная зона", "Entrance, access point", "Вход, точка доступа", {226.2f, -0.4f, -461.2f}},
    {"Forest Castle", "Лесной замок", "In front of the castle", "Перед замком", {837.0f, -21.3f, -213.4f}},
    {"Forest Castle: throne room", "Лесной замок: тронный зал", "In front of the royal chamber", "Перед покоями короля", {998.4f, 10.8f, -378.8f}},
    {"Amusement Park", "Парк развлечений", "Stairs in the park", "Лестница в парке", {604.3f, 13.3f, 302.3f}},
    {"Amusement Park: opera", "Парк развлечений: опера", "Opera house", "Оперный театр", {849.1f, 20.8f, 294.8f}},
};

// Reception desks of the DLC arenas (quest layouts q090 / q092), checked in the live game. The q091 arena is not
// listed: its spots are only solid while that quest has loaded them (a teleport there was pushed 24-46 m away).
inline constexpr Warp kArenas[] = {
    {"Trials of Sand", "Испытания песка", "Desert, far west · reception", "Пустыня, дальний запад · регистрация", {-1154.7f, -34.8f, -384.7f}},
    {"Forest arena", "Арена в Лесной зоне", "Boss fights · reception and shop", "Бои с боссами · регистрация и торговец", {533.5f, -25.1f, -577.3f}},
};

inline constexpr Warp kRedDots[] = {
    {"BBJ", "BBJ", "Abandoned Factory area, mid-air by a wall", "Район Заброшенного завода, в воздухе у стены", {-614.1346436f, -9.26349926f, 470.4415894f}},
    {"Shit Clip", "Shit Clip", "City Ruins, overgrown street · clip through a wall", "Руины города, заросшая улица · клип сквозь стену", {8.293560028f, 0.1906298399f, 299.333313f}},
    {"FRC / Escalator Clip", "FRC / Escalator Clip", "Commercial Facility (Facility Root Clip) · escalator", "Торговый центр (Facility Root Clip) · эскалатор", {139.9146576f, 1.281329155f, -156.8749695f}},
    {"Pit Jump", "Pit Jump", "Desert, a pit · jump", "Пустыня, провал · прыжок", {52.14932632f, -66.78956604f, -424.0651245f}},
    {"007 Plunge", "007 Plunge", "Desert, dunes by ruined buildings · plunge", "Пустыня, дюны у руин · удар в падении", {-36.58647156f, -45.65612793f, -540.5149536f}},
    {"Under the Pipe", "Under the Pipe", "Desert, rocky canyon · under the pipe", "Пустыня, скалистый каньон · под трубой", {-424.688324f, -17.48782539f, -677.5863037f}},
    {"Oiled Rock", "Oiled Rock", "Desert, canyon by the oasis", "Пустыня, каньон у оазиса", {-880.3734131f, -10.07034111f, -114.8448944f}},
    {"Reverse Barricade", "Reverse Barricade", "Desert, road barricade · crossed backwards", "Пустыня, заграждение · в обратную сторону", {-476.908844f, -0.01514256001f, -197.1511536f}},
    {"Stubby OOB", "Stubby OOB", "Desert · out of bounds", "Пустыня · выход за карту", {-309.9678345f, 11.27253914f, -76.14994049f}},
    {"Railing Clip", "Railing Clip", "City Ruins, by the Commercial Facility · railing clip", "Руины города, у Торгового центра · клип в перилах", {171.9150085f, 13.88848019f, -168.8201141f}},
    {"Tree Clip", "Tree Clip", "Forest Zone, giant tree · clip", "Лесная зона, огромное дерево · клип", {505.6756287f, -26.82228851f, -402.0822144f}},
    {"Mushroom Clip", "Mushroom Clip", "Forest Zone, mossy rock · clip", "Лесная зона, мшистая скала · клип", {500.1080017f, -18.03734589f, -391.8441162f}},
    {"Castle Skip", "Castle Skip", "Forest Castle wall · skip", "Стена Лесного замка · пропуск", {939.4246826f, -31.8599987f, -364.5061951f}},
    {"Castle Plunge", "Castle Plunge", "Forest Castle, ruined courtyard · plunge", "Лесной замок, руины двора · удар в падении", {883.7270508f, 27.51751328f, -308.8825073f}},
    {"Gate Clip", "Gate Clip", "Forest Zone, gate in a stone wall · clip", "Лесная зона, ворота в каменной стене · клип", {611.9493408f, -40.17249298f, -138.026474f}},
    {"Park Plunge", "Park Plunge", "Amusement Park, from above · plunge", "Парк развлечений, сверху · удар в падении", {511.1660156f, 16.44798851f, 285.0306396f}},
    {"Park Box Clip", "Park Box Clip", "Amusement Park, by the crates · clip", "Парк развлечений, у ящиков · клип", {616.5217285f, 13.32746887f, 351.0013428f}},
    {"Park to Res Camp", "Park to Res Camp", "Between the Amusement Park and the Resistance Camp", "Между Парком и Лагерем Сопротивления", {377.2723083f, -0.1899940968f, 359.7017212f}},
    {"Building Climb", "Building Climb", "City Ruins, building wall · climb", "Руины города, стена здания · подъём", {389.8188477f, 2.701360703f, 258.3286133f}},
    {"Flooded Plunge", "Flooded Plunge", "Above the Flooded City · plunge", "Над Затопленным городом · удар в падении", {341.3547668f, 13.39050388f, 647.4865112f}},
};

inline constexpr Warp kAEnding[] = {
    {"Crane Skip", "Crane Skip", "Prologue factory, crane · skip", "Завод из пролога, кран · пропуск", {-647.9671631f, -0.00618994236f, 442.992218f}},
    {"Bridge Skip", "Bridge Skip", "Prologue factory, bridge · skip", "Завод из пролога, мост · пропуск", {-557.1624146f, 37.385746f, 339.7683105f}},
    {"Lava OOB", "Lava OOB", "Prologue factory, lava passage · out of bounds", "Завод из пролога, лавовый проход · выход за карту", {-476.9242554f, 35.74295807f, 311.7558594f}},
    {"Engels Swag", "Engels Swag", "Prologue, by Engels", "Пролог, у Энгельса", {-464.3654785f, 12.89531708f, 548.3460693f}},
    {"Wschsengels", "Wschsengels", "Prologue, Engels · runner wschseng's version", "Пролог, Энгельс · вариант раннера wschseng", {-440.8577271f, 32.56860352f, 969.8424072f}},
    {"City Ruins Plunge", "City Ruins Plunge", "City Ruins, rooftop by the landing spot · plunge", "Руины города, крыша у высадки · удар в падении", {-91.36110687f, 60.32508087f, 657.447998f}},
    {"Desert Barricade", "Desert Barricade", "Desert, road barricade · skip", "Пустыня, заграждение на дороге · обход", {-449.0111084f, 3.658255577f, -144.8113098f}},
    {"Housing Slide", "Housing Slide", "Desert, sand slope to the Housing Complex · slide", "Пустыня, склон к Жилому комплексу · скольжение", {-423.7272949f, -2.72300601f, -656.8052979f}},
    {"Desert Housing", "Desert Housing", "Desert, Housing Complex", "Пустыня, Жилой комплекс", {-135.3109283f, -72.1519165f, -674.4573364f}},
    {"Platformless", "Platformless", "Housing Complex, inside · without the platform", "Жилой комплекс, внутри · без платформы", {68.24066162f, -84.72198486f, -566.5601807f}},
    {"Early Don", "Early Don", "Under the desert, near Adam's fight", "Под пустыней, у места боя с Адамом", {61.01496887f, -103.2772827f, -526.0592041f}},
    {"Box Clip / Boxless", "Box Clip / Boxless", "Desert, sand slope · clip with a crate or without", "Пустыня, склон · клип с ящиком или без", {-193.0847626f, -21.63484955f, -430.5201111f}},
    {"Let's Play", "Let's Play", "Amusement Park, stairs · skips the tank cutscene", "Парк, лестница · пропуск ролика с танком", {604.3236084f, 13.32748032f, 302.3002625f}},
    {"Obama Clip", "Obama Clip", "Pascal's Village · clip", "Деревня Паскаля · клип", {464.971283f, 15.51146984f, -45.19567108f}},
    {"Dan's Hole", "Dan's Hole", "Monochrome corridors · a hole", "Монохромные коридоры · провал", {-41.53388596f, 52.99628067f, 708.9450073f}},
    {"Skype Glitch Plunge", "Skype Glitch Plunge", "Rocky gorge with a waterfall · plunge", "Ущелье с водопадом · удар в падении", {159.3785706f, -33.97693253f, 301.7878113f}},
    {"EDS Voidout", "EDS Voidout", "Amusement Park · fall into the void, respawn", "Парк · падение в пустоту и возрождение", {431.8598328f, -0.1834000349f, 294.9081116f}},
    {"Rainbow Road", "Rainbow Road", "Forest Zone, mossy cliffs", "Лесная зона, мшистые скалы", {651.1810913f, -66.18862152f, -270.4514465f}},
    {"Castle Skip", "Castle Skip", "Forest Castle wall · skip", "Стена Лесного замка · пропуск", {939.4246826f, -31.8599987f, -364.5061951f}},
    {"Shore Fight", "Shore Fight", "Flooded City shore · fight", "Берег Затопленного города · бой", {360.0169678f, 9.520748138f, 687.0420532f}},
    {"CCC", "CCC", "Copied City Clip · dark cave on the way", "Copied City Clip · пещера по пути в Копир. город", {284.6212769f, -37.72412491f, 454.8380432f}},
    {"Mansplaining", "Mansplaining", "Copied City · skips Adam's long monologue", "Копированный город · пропуск монолога Адама", {250.9987793f, -112.0854797f, 630.0366821f}},
    {"Eat Ass", "Eat Ass", "Abandoned Factory, elevator · early activation", "Заброшенный завод, лифт · ранняя активация", {-581.1045532f, 0.9106545448f, 439.3626099f}},
    {"Factory V2", "Factory V2", "Abandoned Factory, inside · route version 2", "Завод, внутри · вторая версия маршрута", {-525.9864502f, 0.7824599743f, 449.934906f}},
    {"Wschseng's Elevator", "Wschseng's Elevator", "Under the factory, before the boss · wschseng", "Под заводом, перед боссом · раннер wschseng", {-617.2134399f, -133.1156006f, 214.4011993f}},
    {"Shabu", "Shabu", "Abandoned Factory · named after runner Shabu Shabu", "Завод · в честь раннера Shabu Shabu", {-456.4382629f, 59.98922729f, 221.5089569f}},
};

}  // namespace warps
