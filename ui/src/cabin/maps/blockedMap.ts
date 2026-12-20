/**
 * What the Maps app says instead of the map when the player plays on a map ReuzPlay doesn't allow (the host
 * tells: a map by HVT, Heavy Vehicles Turkey), in the game's language: every language the game has, by
 * its own codes (`locale/<code>` in its archives). HVT and ReuzPlay are names, the same in every language.
 * The game shows Silesian players Polish (pl_si), and so does this.
 */
export const HVT_MAP_MESSAGES: Record<string, string> = {
  bg_bg: 'Картите от HVT не са разрешени в ReuzPlay. Свържете се с ReuzPlay, за да научите повече.',
  ca_es: "Els mapes d'HVT no estan permesos a ReuzPlay. Contacta amb ReuzPlay per saber-ne més.",
  cs_cz: 'Mapy od HVT nejsou ve ReuzPlay povoleny. Pro více informací kontaktujte ReuzPlay.',
  da_dk: 'Kort fra HVT er ikke tilladt i ReuzPlay. Kontakt ReuzPlay for at få mere at vide.',
  de_de: 'Karten von HVT sind in ReuzPlay nicht erlaubt. Kontaktiere ReuzPlay, um mehr zu erfahren.',
  el_gr: 'Οι χάρτες της HVT δεν επιτρέπονται στο ReuzPlay. Επικοινωνήστε με το ReuzPlay για να μάθετε περισσότερα.',
  en_gb: 'Maps by HVT are not allowed in ReuzPlay. Contact ReuzPlay to learn more.',
  en_us: 'Maps by HVT are not allowed in ReuzPlay. Contact ReuzPlay to learn more.',
  es_es: 'Los mapas de HVT no están permitidos en ReuzPlay. Contacta con ReuzPlay para saber más.',
  es_la: 'Los mapas de HVT no están permitidos en ReuzPlay. Comunícate con ReuzPlay para saber más.',
  et_ee: 'HVT kaardid ei ole ReuzPlays lubatud. Lisateabe saamiseks võta ühendust ReuzPlayga.',
  eu_es: 'HVTren mapak ez daude baimenduta ReuzPlayn. Jarri harremanetan ReuzPlayrekin gehiago jakiteko.',
  fi_fi: 'HVT:n kartat eivät ole sallittuja ReuzPlayssa. Ota yhteyttä ReuzPlayhin saadaksesi lisätietoja.',
  fr_ca: 'Les cartes de HVT ne sont pas permises dans ReuzPlay. Communiquez avec ReuzPlay pour en savoir plus.',
  fr_fr: 'Les cartes de HVT ne sont pas autorisées dans ReuzPlay. Contactez ReuzPlay pour en savoir plus.',
  gl_es: 'Os mapas de HVT non están permitidos en ReuzPlay. Contacta con ReuzPlay para saber máis.',
  hr_hr: 'Karte od HVT-a nisu dopuštene u ReuzPlayu. Za više informacija obratite se ReuzPlayu.',
  hu_hu: 'A HVT térképei nem engedélyezettek a ReuzPlayben. További információért lépj kapcsolatba a ReuzPlayjel.',
  it_it: 'Le mappe di HVT non sono consentite in ReuzPlay. Contatta ReuzPlay per saperne di più.',
  ja_jp: 'HVTのマップはReuzPlayでは使用できません。詳しくはReuzPlayにお問い合わせください。',
  ka_ge: 'HVT-ის რუკები ReuzPlay-ში დაშვებული არ არის. მეტის გასაგებად დაუკავშირდით ReuzPlay-ს.',
  ko_kr: 'HVT의 지도는 ReuzPlay에서 허용되지 않습니다. 자세한 내용은 ReuzPlay에 문의하세요.',
  lt_lt: 'HVT žemėlapiai ReuzPlay neleidžiami. Norėdami sužinoti daugiau, susisiekite su ReuzPlay.',
  lv_lv: 'HVT kartes ReuzPlay nav atļautas. Lai uzzinātu vairāk, sazinieties ar ReuzPlay.',
  mk_mk: 'Мапите од HVT не се дозволени во ReuzPlay. Контактирајте го ReuzPlay за да дознаете повеќе.',
  nl_nl: 'Kaarten van HVT zijn niet toegestaan in ReuzPlay. Neem contact op met ReuzPlay voor meer informatie.',
  no_no: 'Kart fra HVT er ikke tillatt i ReuzPlay. Kontakt ReuzPlay for å finne ut mer.',
  pl_pl: 'Mapy od HVT nie są dozwolone w ReuzPlay. Skontaktuj się z ReuzPlay, aby dowiedzieć się więcej.',
  pl_si: 'Mapy od HVT nie są dozwolone w ReuzPlay. Skontaktuj się z ReuzPlay, aby dowiedzieć się więcej.',
  pt_br: 'Mapas da HVT não são permitidos no ReuzPlay. Entre em contato com o ReuzPlay para saber mais.',
  pt_pt: 'Os mapas da HVT não são permitidos no ReuzPlay. Contacte o ReuzPlay para saber mais.',
  ro_ro: 'Hărțile HVT nu sunt permise în ReuzPlay. Contactează ReuzPlay pentru a afla mai multe.',
  ru_ru: 'Карты от HVT не разрешены в ReuzPlay. Свяжитесь с ReuzPlay, чтобы узнать больше.',
  sk_sk: 'Mapy od HVT nie sú vo ReuzPlay povolené. Pre viac informácií kontaktujte ReuzPlay.',
  sl_sl: 'Zemljevidi HVT v ReuzPlayu niso dovoljeni. Za več informacij se obrnite na ReuzPlay.',
  sr_sp: 'Mape od HVT-a nisu dozvoljene u ReuzPlay-u. Kontaktirajte ReuzPlay da saznate više.',
  sr_sr: 'Мапе од HVT-а нису дозвољене у ReuzPlay-у. Контактирајте ReuzPlay да сазнате више.',
  sv_se: 'Kartor från HVT är inte tillåtna i ReuzPlay. Kontakta ReuzPlay för att få veta mer.',
  tr_tr: "HVT haritalarına ReuzPlay'de izin verilmiyor. Daha fazla bilgi için ReuzPlay ile iletişime geçin.",
  uk_uk: "Карти від HVT не дозволені у ReuzPlay. Зв'яжіться з ReuzPlay, щоб дізнатися більше.",
  vi_vn: 'Bản đồ của HVT không được phép sử dụng trong ReuzPlay. Liên hệ ReuzPlay để tìm hiểu thêm.',
  zh_cn: 'ReuzPlay 不允许使用 HVT 的地图。如需了解详情，请联系 ReuzPlay。',
  zh_tw: 'ReuzPlay 不允許使用 HVT 的地圖。如需瞭解詳情，請聯絡 ReuzPlay。',
}

/** The message in the game's `language`, or English for one not listed (a mod's). */
export function hvtMapMessage(language: string | null): string {
  return HVT_MAP_MESSAGES[language ?? ''] ?? HVT_MAP_MESSAGES.en_us
}
