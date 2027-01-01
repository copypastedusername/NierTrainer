use serde::Serialize;

use crate::game::Vec3;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Warp {
    pub en: &'static str,
    pub ru: &'static str,
    pub hint_en: &'static str,
    pub hint_ru: &'static str,
    pub pos: Vec3,
}

pub const LOCATIONS: &[Warp] = &[
    Warp { en: "Resistance Camp", ru: "Лагерь Сопротивления", hint_en: "Access point", hint_ru: "Точка доступа", pos: Vec3 { x: 242.7, y: 9.4, z: 671.9 } },
    Warp { en: "City Ruins", ru: "Руины города", hint_en: "Centre, access point", hint_ru: "Центр, точка доступа", pos: Vec3 { x: -9.7, y: 1.7, z: 330.4 } },
    Warp { en: "City Ruins: rooftop", ru: "Руины города: крыша", hint_en: "Where you first land in the city", hint_ru: "Место первой высадки в городе", pos: Vec3 { x: -106.9, y: 61.3, z: 664.1 } },
    Warp { en: "Commercial Facility", ru: "Торговый центр", hint_en: "City Ruins, access point", hint_ru: "Руины города, точка доступа", pos: Vec3 { x: 97.9, y: 0.7, z: 91.2 } },
    Warp { en: "Abandoned Factory", ru: "Заброшенный завод", hint_en: "Entrance", hint_ru: "Вход", pos: Vec3 { x: -435.7, y: -19.0, z: 619.4 } },
    Warp { en: "Pascal's Village", ru: "Деревня Паскаля", hint_en: "Access point", hint_ru: "Точка доступа", pos: Vec3 { x: 467.7, y: 11.1, z: -37.1 } },
    Warp { en: "Flooded City", ru: "Затопленный город", hint_en: "Access point", hint_ru: "Точка доступа", pos: Vec3 { x: 468.9, y: -62.3, z: 633.5 } },
    Warp { en: "Desert: camp", ru: "Пустыня: лагерь", hint_en: "Entrance, access point", hint_ru: "Вход, точка доступа", pos: Vec3 { x: -178.1, y: 11.7, z: 21.3 } },
    Warp { en: "Desert: oasis", ru: "Пустыня: оазис", hint_en: "Access point", hint_ru: "Точка доступа", pos: Vec3 { x: -891.9, y: -10.6, z: -73.4 } },
    Warp { en: "Desert: depths", ru: "Пустыня: глубина", hint_en: "Access point deep in the desert", hint_ru: "Точка доступа в глубине пустыни", pos: Vec3 { x: -1014.6, y: -4.4, z: -549.1 } },
    Warp { en: "Housing Complex", ru: "Жилой комплекс", hint_en: "Desert, access point", hint_ru: "Пустыня, точка доступа", pos: Vec3 { x: -109.3, y: -83.9, z: -815.2 } },
    Warp { en: "Forest Zone", ru: "Лесная зона", hint_en: "Entrance, access point", hint_ru: "Вход, точка доступа", pos: Vec3 { x: 226.2, y: -0.4, z: -461.2 } },
    Warp { en: "Forest Castle", ru: "Лесной замок", hint_en: "In front of the castle", hint_ru: "Перед замком", pos: Vec3 { x: 837.0, y: -21.3, z: -213.4 } },
    Warp { en: "Forest Castle: throne room", ru: "Лесной замок: тронный зал", hint_en: "In front of the royal chamber", hint_ru: "Перед покоями короля", pos: Vec3 { x: 998.4, y: 10.8, z: -378.8 } },
    Warp { en: "Amusement Park", ru: "Парк развлечений", hint_en: "Stairs in the park", hint_ru: "Лестница в парке", pos: Vec3 { x: 604.3, y: 13.3, z: 302.3 } },
    Warp { en: "Amusement Park: opera", ru: "Парк развлечений: опера", hint_en: "Opera house", hint_ru: "Оперный театр", pos: Vec3 { x: 849.1, y: 20.8, z: 294.8 } },
];

pub const ARENAS: &[Warp] = &[
    Warp { en: "Trials of Sand", ru: "Испытания песка", hint_en: "Desert, far west · reception", hint_ru: "Пустыня, дальний запад · регистрация", pos: Vec3 { x: -1154.7, y: -34.8, z: -384.7 } },
    Warp { en: "Forest arena", ru: "Арена в Лесной зоне", hint_en: "Boss fights · reception and shop", hint_ru: "Бои с боссами · регистрация и торговец", pos: Vec3 { x: 533.5, y: -25.1, z: -577.3 } },
];

pub const RED_DOTS: &[Warp] = &[
    Warp { en: "BBJ", ru: "BBJ", hint_en: "Abandoned Factory area, mid-air by a wall", hint_ru: "Район Заброшенного завода, в воздухе у стены", pos: Vec3 { x: -614.1346436, y: -9.26349926, z: 470.4415894 } },
    Warp { en: "Shit Clip", ru: "Shit Clip", hint_en: "City Ruins, overgrown street · clip through a wall", hint_ru: "Руины города, заросшая улица · клип сквозь стену", pos: Vec3 { x: 8.293560028, y: 0.1906298399, z: 299.333313 } },
    Warp { en: "FRC / Escalator Clip", ru: "FRC / Escalator Clip", hint_en: "Commercial Facility (Facility Root Clip) · escalator", hint_ru: "Торговый центр (Facility Root Clip) · эскалатор", pos: Vec3 { x: 139.9146576, y: 1.281329155, z: -156.8749695 } },
    Warp { en: "Pit Jump", ru: "Pit Jump", hint_en: "Desert, a pit · jump", hint_ru: "Пустыня, провал · прыжок", pos: Vec3 { x: 52.14932632, y: -66.78956604, z: -424.0651245 } },
    Warp { en: "007 Plunge", ru: "007 Plunge", hint_en: "Desert, dunes by ruined buildings · plunge", hint_ru: "Пустыня, дюны у руин · удар в падении", pos: Vec3 { x: -36.58647156, y: -45.65612793, z: -540.5149536 } },
    Warp { en: "Under the Pipe", ru: "Under the Pipe", hint_en: "Desert, rocky canyon · under the pipe", hint_ru: "Пустыня, скалистый каньон · под трубой", pos: Vec3 { x: -424.688324, y: -17.48782539, z: -677.5863037 } },
    Warp { en: "Oiled Rock", ru: "Oiled Rock", hint_en: "Desert, canyon by the oasis", hint_ru: "Пустыня, каньон у оазиса", pos: Vec3 { x: -880.3734131, y: -10.07034111, z: -114.8448944 } },
    Warp { en: "Reverse Barricade", ru: "Reverse Barricade", hint_en: "Desert, road barricade · crossed backwards", hint_ru: "Пустыня, заграждение · в обратную сторону", pos: Vec3 { x: -476.908844, y: -0.01514256001, z: -197.1511536 } },
    Warp { en: "Stubby OOB", ru: "Stubby OOB", hint_en: "Desert · out of bounds", hint_ru: "Пустыня · выход за карту", pos: Vec3 { x: -309.9678345, y: 11.27253914, z: -76.14994049 } },
    Warp { en: "Railing Clip", ru: "Railing Clip", hint_en: "City Ruins, by the Commercial Facility · railing clip", hint_ru: "Руины города, у Торгового центра · клип в перилах", pos: Vec3 { x: 171.9150085, y: 13.88848019, z: -168.8201141 } },
    Warp { en: "Tree Clip", ru: "Tree Clip", hint_en: "Forest Zone, giant tree · clip", hint_ru: "Лесная зона, огромное дерево · клип", pos: Vec3 { x: 505.6756287, y: -26.82228851, z: -402.0822144 } },
    Warp { en: "Mushroom Clip", ru: "Mushroom Clip", hint_en: "Forest Zone, mossy rock · clip", hint_ru: "Лесная зона, мшистая скала · клип", pos: Vec3 { x: 500.1080017, y: -18.03734589, z: -391.8441162 } },
    Warp { en: "Castle Skip", ru: "Castle Skip", hint_en: "Forest Castle wall · skip", hint_ru: "Стена Лесного замка · пропуск", pos: Vec3 { x: 939.4246826, y: -31.8599987, z: -364.5061951 } },
    Warp { en: "Castle Plunge", ru: "Castle Plunge", hint_en: "Forest Castle, ruined courtyard · plunge", hint_ru: "Лесной замок, руины двора · удар в падении", pos: Vec3 { x: 883.7270508, y: 27.51751328, z: -308.8825073 } },
    Warp { en: "Gate Clip", ru: "Gate Clip", hint_en: "Forest Zone, gate in a stone wall · clip", hint_ru: "Лесная зона, ворота в каменной стене · клип", pos: Vec3 { x: 611.9493408, y: -40.17249298, z: -138.026474 } },
    Warp { en: "Park Plunge", ru: "Park Plunge", hint_en: "Amusement Park, from above · plunge", hint_ru: "Парк развлечений, сверху · удар в падении", pos: Vec3 { x: 511.1660156, y: 16.44798851, z: 285.0306396 } },
    Warp { en: "Park Box Clip", ru: "Park Box Clip", hint_en: "Amusement Park, by the crates · clip", hint_ru: "Парк развлечений, у ящиков · клип", pos: Vec3 { x: 616.5217285, y: 13.32746887, z: 351.0013428 } },
    Warp { en: "Park to Res Camp", ru: "Park to Res Camp", hint_en: "Between the Amusement Park and the Resistance Camp", hint_ru: "Между Парком и Лагерем Сопротивления", pos: Vec3 { x: 377.2723083, y: -0.1899940968, z: 359.7017212 } },
    Warp { en: "Building Climb", ru: "Building Climb", hint_en: "City Ruins, building wall · climb", hint_ru: "Руины города, стена здания · подъём", pos: Vec3 { x: 389.8188477, y: 2.701360703, z: 258.3286133 } },
    Warp { en: "Flooded Plunge", ru: "Flooded Plunge", hint_en: "Above the Flooded City · plunge", hint_ru: "Над Затопленным городом · удар в падении", pos: Vec3 { x: 341.3547668, y: 13.39050388, z: 647.4865112 } },
];

pub const A_ENDING: &[Warp] = &[
    Warp { en: "Crane Skip", ru: "Crane Skip", hint_en: "Prologue factory, crane · skip", hint_ru: "Завод из пролога, кран · пропуск", pos: Vec3 { x: -647.9671631, y: -0.00618994236, z: 442.992218 } },
    Warp { en: "Bridge Skip", ru: "Bridge Skip", hint_en: "Prologue factory, bridge · skip", hint_ru: "Завод из пролога, мост · пропуск", pos: Vec3 { x: -557.1624146, y: 37.385746, z: 339.7683105 } },
    Warp { en: "Lava OOB", ru: "Lava OOB", hint_en: "Prologue factory, lava passage · out of bounds", hint_ru: "Завод из пролога, лавовый проход · выход за карту", pos: Vec3 { x: -476.9242554, y: 35.74295807, z: 311.7558594 } },
    Warp { en: "Engels Swag", ru: "Engels Swag", hint_en: "Prologue, by Engels", hint_ru: "Пролог, у Энгельса", pos: Vec3 { x: -464.3654785, y: 12.89531708, z: 548.3460693 } },
    Warp { en: "Wschsengels", ru: "Wschsengels", hint_en: "Prologue, Engels · runner wschseng's version", hint_ru: "Пролог, Энгельс · вариант раннера wschseng", pos: Vec3 { x: -440.8577271, y: 32.56860352, z: 969.8424072 } },
    Warp { en: "City Ruins Plunge", ru: "City Ruins Plunge", hint_en: "City Ruins, rooftop by the landing spot · plunge", hint_ru: "Руины города, крыша у высадки · удар в падении", pos: Vec3 { x: -91.36110687, y: 60.32508087, z: 657.447998 } },
    Warp { en: "Desert Barricade", ru: "Desert Barricade", hint_en: "Desert, road barricade · skip", hint_ru: "Пустыня, заграждение на дороге · обход", pos: Vec3 { x: -449.0111084, y: 3.658255577, z: -144.8113098 } },
    Warp { en: "Housing Slide", ru: "Housing Slide", hint_en: "Desert, sand slope to the Housing Complex · slide", hint_ru: "Пустыня, склон к Жилому комплексу · скольжение", pos: Vec3 { x: -423.7272949, y: -2.72300601, z: -656.8052979 } },
    Warp { en: "Desert Housing", ru: "Desert Housing", hint_en: "Desert, Housing Complex", hint_ru: "Пустыня, Жилой комплекс", pos: Vec3 { x: -135.3109283, y: -72.1519165, z: -674.4573364 } },
    Warp { en: "Platformless", ru: "Platformless", hint_en: "Housing Complex, inside · without the platform", hint_ru: "Жилой комплекс, внутри · без платформы", pos: Vec3 { x: 68.24066162, y: -84.72198486, z: -566.5601807 } },
    Warp { en: "Early Don", ru: "Early Don", hint_en: "Under the desert, near Adam's fight", hint_ru: "Под пустыней, у места боя с Адамом", pos: Vec3 { x: 61.01496887, y: -103.2772827, z: -526.0592041 } },
    Warp { en: "Box Clip / Boxless", ru: "Box Clip / Boxless", hint_en: "Desert, sand slope · clip with a crate or without", hint_ru: "Пустыня, склон · клип с ящиком или без", pos: Vec3 { x: -193.0847626, y: -21.63484955, z: -430.5201111 } },
    Warp { en: "Let's Play", ru: "Let's Play", hint_en: "Amusement Park, stairs · skips the tank cutscene", hint_ru: "Парк, лестница · пропуск ролика с танком", pos: Vec3 { x: 604.3236084, y: 13.32748032, z: 302.3002625 } },
    Warp { en: "Obama Clip", ru: "Obama Clip", hint_en: "Pascal's Village · clip", hint_ru: "Деревня Паскаля · клип", pos: Vec3 { x: 464.971283, y: 15.51146984, z: -45.19567108 } },
    Warp { en: "Dan's Hole", ru: "Dan's Hole", hint_en: "Monochrome corridors · a hole", hint_ru: "Монохромные коридоры · провал", pos: Vec3 { x: -41.53388596, y: 52.99628067, z: 708.9450073 } },
    Warp { en: "Skype Glitch Plunge", ru: "Skype Glitch Plunge", hint_en: "Rocky gorge with a waterfall · plunge", hint_ru: "Ущелье с водопадом · удар в падении", pos: Vec3 { x: 159.3785706, y: -33.97693253, z: 301.7878113 } },
    Warp { en: "EDS Voidout", ru: "EDS Voidout", hint_en: "Amusement Park · fall into the void, respawn", hint_ru: "Парк · падение в пустоту и возрождение", pos: Vec3 { x: 431.8598328, y: -0.1834000349, z: 294.9081116 } },
    Warp { en: "Rainbow Road", ru: "Rainbow Road", hint_en: "Forest Zone, mossy cliffs", hint_ru: "Лесная зона, мшистые скалы", pos: Vec3 { x: 651.1810913, y: -66.18862152, z: -270.4514465 } },
    Warp { en: "Castle Skip", ru: "Castle Skip", hint_en: "Forest Castle wall · skip", hint_ru: "Стена Лесного замка · пропуск", pos: Vec3 { x: 939.4246826, y: -31.8599987, z: -364.5061951 } },
    Warp { en: "Shore Fight", ru: "Shore Fight", hint_en: "Flooded City shore · fight", hint_ru: "Берег Затопленного города · бой", pos: Vec3 { x: 360.0169678, y: 9.520748138, z: 687.0420532 } },
    Warp { en: "CCC", ru: "CCC", hint_en: "Copied City Clip · dark cave on the way", hint_ru: "Copied City Clip · пещера по пути в Копир. город", pos: Vec3 { x: 284.6212769, y: -37.72412491, z: 454.8380432 } },
    Warp { en: "Mansplaining", ru: "Mansplaining", hint_en: "Copied City · skips Adam's long monologue", hint_ru: "Копированный город · пропуск монолога Адама", pos: Vec3 { x: 250.9987793, y: -112.0854797, z: 630.0366821 } },
    Warp { en: "Eat Ass", ru: "Eat Ass", hint_en: "Abandoned Factory, elevator · early activation", hint_ru: "Заброшенный завод, лифт · ранняя активация", pos: Vec3 { x: -581.1045532, y: 0.9106545448, z: 439.3626099 } },
    Warp { en: "Factory V2", ru: "Factory V2", hint_en: "Abandoned Factory, inside · route version 2", hint_ru: "Завод, внутри · вторая версия маршрута", pos: Vec3 { x: -525.9864502, y: 0.7824599743, z: 449.934906 } },
    Warp { en: "Wschseng's Elevator", ru: "Wschseng's Elevator", hint_en: "Under the factory, before the boss · wschseng", hint_ru: "Под заводом, перед боссом · раннер wschseng", pos: Vec3 { x: -617.2134399, y: -133.1156006, z: 214.4011993 } },
    Warp { en: "Shabu", ru: "Shabu", hint_en: "Abandoned Factory · named after runner Shabu Shabu", hint_ru: "Завод · в честь раннера Shabu Shabu", pos: Vec3 { x: -456.4382629, y: 59.98922729, z: 221.5089569 } },
];
